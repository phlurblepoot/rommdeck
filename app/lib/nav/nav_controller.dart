import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../sound/ui_sound.dart';
import 'spatial.dart';

export '../sound/ui_sound.dart';
export 'spatial.dart';

/// Every input RommDeck's UI reacts to, whatever produced it: the Rust input
/// hub (`AppEvent.nav`), the keyboard, or an on-screen button hint.
enum NavCommand {
  up,
  down,
  left,
  right,
  confirm,
  back,
  options,
  search,
  tabPrev,
  tabNext,
  panelLeft,
  panelRight,
  start,
  select,
  letterPrev,
  letterNext;

  NavDirection? get direction => switch (this) {
    up => NavDirection.up,
    down => NavDirection.down,
    left => NavDirection.left,
    right => NavDirection.right,
    _ => null,
  };
}

/// Handles a command for a layer (or for the app root). Returns true when used.
typedef NavCommandHandler = bool Function(NavCommand command);

/// Hears the sound a used command makes. A [generic] sound (a plain confirm
/// or back) gives way to a specific one the same input made, such as a
/// folder opening (`sound/ui_sounds.dart`).
typedef NavSoundSink = void Function(UiSound sound, {required bool generic});

/// One registered focusable.
class NavNode {
  NavNode({required this.id});

  String id;
  String? group;

  /// Shown in the status bar's centre pill while focused.
  String? label;

  /// Tints the shell background while focused.
  Color? color;

  /// The (A) button hint while focused, e.g. "Open" or "Play".
  String? confirmLabel;
  VoidCallback? onConfirm;
  VoidCallback? onOptions;

  /// The sound confirming makes; null is the generic `select`.
  UiSound? confirmSound;
  bool autofocus = false;

  /// A text field: confirm starts editing instead of activating.
  FocusNode? textFocus;

  /// Current global rectangle, or null when not laid out.
  Rect? Function() rectOf = () => null;

  /// Scrolls the node into view.
  void Function() reveal = () {};

  /// True while this node shows focus (it is focused in the active layer).
  final ValueNotifier<bool> focused = ValueNotifier(false);

  NavLayer? layer;

  NavCandidate? candidate() {
    final r = rectOf();
    if (r == null || r.isEmpty) return null;
    return NavCandidate(id, r, group: group);
  }
}

/// A set of focusables that navigate among themselves: a page or a dialog.
class NavLayer {
  NavLayer._(this.scopeId, {required this.modal, required this.remember});

  /// Stable id used to remember focus, e.g. `home` or `game/104`.
  final String scopeId;

  /// Modal layers (dialogs) swallow commands they do not handle.
  final bool modal;

  /// Whether focus is remembered under [scopeId] for the next visit.
  final bool remember;
  Map<String, NavGroupRules> groups = const {};
  NavCommandHandler? onCommand;

  final Map<String, NavNode> nodes = {};
  final Map<String, String> groupMemory = {};
  String? focusedId;
  Rect? lastRect;

  /// How the current focus was chosen. Automatic choices can be replaced by
  /// better ones as nodes register: remembered > autofocus > reading order.
  FocusSource source = FocusSource.none;

  /// The current focus was picked automatically, not by the user.
  bool get focusIsAuto => source.index < FocusSource.restored.index;

  /// A remembered focus to restore as soon as that node registers.
  String? restoreId;
  bool _ensureScheduled = false;
  bool disposed = false;

  NavNode? get focusedNode => focusedId == null ? null : nodes[focusedId];
}

/// How a layer's current focus was chosen.
enum FocusSource { none, readingOrder, nearest, autofocus, restored, user }

/// What the shell shows about the current focus.
@immutable
class NavFocusInfo {
  const NavFocusInfo({
    this.label,
    this.color,
    this.canConfirm = false,
    this.confirmLabel,
    this.hasOptions = false,
    this.modal = false,
  });

  final String? label;
  final Color? color;

  /// Confirm does something here.
  final bool canConfirm;

  /// What Confirm does, as the item says it; null when it says nothing
  /// (the hint then reads "Select"), or when Confirm does nothing.
  final String? confirmLabel;
  final bool hasOptions;
  final bool modal;

  @override
  bool operator ==(Object other) =>
      other is NavFocusInfo &&
      other.label == label &&
      other.color == color &&
      other.canConfirm == canConfirm &&
      other.confirmLabel == confirmLabel &&
      other.hasOptions == hasOptions &&
      other.modal == modal;

  @override
  int get hashCode =>
      Object.hash(label, color, canConfirm, confirmLabel, hasOptions, modal);
}

/// RommDeck's own focus system (design 05 §5.6). Flutter's focus traversal is
/// not used: focusables register a rectangle and group with the active layer,
/// directional commands pick the nearest candidate, and each layer remembers
/// its last focus by scope id.
class NavController {
  final List<NavLayer> _layers = [];
  final Map<String, String> _memory = {};
  final List<NavCommandHandler> _rootHandlers = [];

  final ValueNotifier<NavFocusInfo> focusInfo = ValueNotifier(
    const NavFocusInfo(),
  );
  bool _publishScheduled = false;

  NavLayer? get activeLayer => _layers.isEmpty ? null : _layers.last;
  bool get hasModal => _layers.any((l) => l.modal);
  NavNode? get focusedNode => activeLayer?.focusedNode;

  /// The remembered focus for a scope, if any.
  String? rememberedFocus(String scopeId) => _memory[scopeId];

  /// Hears what each used command sounds like (the UI sounds set it).
  NavSoundSink? sounds;

  void _sound(UiSound sound, {bool generic = true}) =>
      sounds?.call(sound, generic: generic);

  /// [node] was confirmed by a tap or click: the same sound as A.
  void confirmed(NavNode node) => _sound(
    node.confirmSound ?? UiSound.select,
    generic: node.confirmSound == null,
  );

  // ---------- Layers ----------

  NavLayer pushLayer(
    String scopeId, {
    bool modal = false,
    bool remember = true,
  }) {
    final previous = activeLayer;
    final layer = NavLayer._(scopeId, modal: modal, remember: remember)
      ..restoreId = remember ? _memory[scopeId] : null;
    _layers.add(layer);
    _showFocus(previous, false);
    _publish();
    return layer;
  }

  void removeLayer(NavLayer layer) {
    final wasActive = identical(layer, activeLayer);
    layer.disposed = true;
    if (layer.remember && layer.focusedId != null && !layer.focusIsAuto) {
      _memory[layer.scopeId] = layer.focusedId!;
    }
    _showFocus(layer, false);
    _layers.remove(layer);
    if (wasActive) {
      final now = activeLayer;
      if (now != null) {
        _showFocus(now, true);
        _scheduleEnsureFocus(now);
      }
    }
    _publish();
  }

  /// Forget the remembered focus of [scopeId] (e.g. after a filter change).
  void forget(String scopeId) => _memory.remove(scopeId);

  // ---------- Nodes ----------

  void register(NavLayer layer, NavNode node) {
    node.layer = layer;
    layer.nodes[node.id] = node;
    if (node.id == layer.focusedId) {
      // The focused node came back (rebuilt or scrolled back into the cache).
      node.focused.value = identical(layer, activeLayer);
      if (identical(layer, activeLayer)) _publish();
    }
    _scheduleEnsureFocus(layer);
  }

  void unregister(NavNode node) {
    final layer = node.layer;
    if (layer == null) return;
    if (identical(layer.nodes[node.id], node)) {
      layer.nodes.remove(node.id);
      // Its last known rect stays in layer.lastRect, so a later move or the
      // nearest-node fallback starts from where it was.
      if (layer.focusedId == node.id) _scheduleEnsureFocus(layer);
    }
    node.focused.value = false;
    node.layer = null;
  }

  /// Re-key a node whose id changed while mounted.
  void rekey(NavNode node, String newId) {
    final layer = node.layer;
    if (layer == null) {
      node.id = newId;
      return;
    }
    unregister(node);
    node.id = newId;
    register(layer, node);
  }

  void _scheduleEnsureFocus(NavLayer layer) {
    if (layer._ensureScheduled || layer.disposed) return;
    layer._ensureScheduled = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      layer._ensureScheduled = false;
      _ensureFocus(layer);
    });
    SchedulerBinding.instance.ensureVisualUpdate();
  }

  void _ensureFocus(NavLayer layer) {
    if (layer.disposed || layer.nodes.isEmpty) return;
    final nodes = layer.nodes;
    final current = layer.focusedId;
    final present = current != null && nodes.containsKey(current);

    // 1. A remembered focus beats anything picked automatically.
    final restore = layer.restoreId;
    if (restore != null && nodes.containsKey(restore) && layer.focusIsAuto) {
      layer.restoreId = null;
      _setFocus(
        layer,
        nodes[restore]!,
        reveal: true,
        source: FocusSource.restored,
      );
      return;
    }

    // 2. A node that asks for focus beats reading order (it may register
    //    later, e.g. the first tile of a grid that is still loading).
    if (current == null ||
        (present && layer.source == FocusSource.readingOrder)) {
      final wanted = nodes.values.where((n) => n.autofocus).firstOrNull;
      if (wanted != null) {
        if (wanted.id != current) {
          _setFocus(
            layer,
            wanted,
            reveal: false,
            source: FocusSource.autofocus,
          );
        }
        return;
      }
    }
    if (present) return;

    // 3. Nothing focused yet: the first node in reading order. The focused
    //    node went away (removed, or scrolled out of a lazy list): whatever is
    //    now nearest to where it was.
    if (current == null) {
      final first = firstInReadingOrder(_candidates(layer));
      if (first != null) {
        _setFocus(
          layer,
          nodes[first.id]!,
          reveal: false,
          source: FocusSource.readingOrder,
        );
      }
    } else {
      final pick = _nearestTo(layer, layer.lastRect);
      if (pick != null) {
        _setFocus(layer, pick, reveal: false, source: FocusSource.nearest);
      }
    }
  }

  NavNode? _nearestTo(NavLayer layer, Rect? rect) {
    if (rect == null) {
      final first = firstInReadingOrder(_candidates(layer));
      return first == null ? null : layer.nodes[first.id];
    }
    NavNode? best;
    var bestD = double.infinity;
    for (final c in _candidates(layer)) {
      final d = (c.rect.center - rect.center).distanceSquared;
      if (d < bestD) {
        bestD = d;
        best = layer.nodes[c.id];
      }
    }
    return best;
  }

  Iterable<NavCandidate> _candidates(NavLayer layer) sync* {
    for (final n in layer.nodes.values) {
      final c = n.candidate();
      if (c != null) yield c;
    }
  }

  // ---------- Focus ----------

  /// Focus [node] (from a tap, hover or code). Ignored for inactive layers.
  void focusNode(NavNode node, {bool reveal = true}) {
    final layer = node.layer;
    if (layer == null || !identical(layer, activeLayer)) return;
    if (layer.focusedId == node.id && !layer.focusIsAuto) return;
    _setFocus(layer, node, reveal: reveal, source: FocusSource.user);
  }

  /// Focus the node with [id] in the active layer, if registered.
  bool focusId(String id, {bool reveal = true}) {
    final layer = activeLayer;
    final node = layer?.nodes[id];
    if (layer == null || node == null) return false;
    _setFocus(layer, node, reveal: reveal, source: FocusSource.user);
    return true;
  }

  void _setFocus(
    NavLayer layer,
    NavNode node, {
    required bool reveal,
    required FocusSource source,
  }) {
    final previous = layer.focusedNode;
    if (previous != null && !identical(previous, node)) {
      previous.focused.value = false;
    }
    layer.focusedId = node.id;
    layer.source = source;
    final auto = layer.focusIsAuto;
    if (!auto) layer.restoreId = null;
    layer.lastRect = node.rectOf() ?? layer.lastRect;
    if (!auto) {
      if (node.group != null) layer.groupMemory[node.group!] = node.id;
      if (layer.remember) _memory[layer.scopeId] = node.id;
    }
    final active = identical(layer, activeLayer);
    node.focused.value = active;
    if (active) {
      if (reveal) node.reveal();
      _publish();
    }
  }

  void _showFocus(NavLayer? layer, bool show) {
    final node = layer?.focusedNode;
    if (node != null) node.focused.value = show;
  }

  /// Publishes [focusInfo]. Listeners rebuild widgets, so while a frame is
  /// being built this waits for the frame to finish.
  void _publish() {
    if (_publishScheduled) return;
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      _publishScheduled = true;
      SchedulerBinding.instance.addPostFrameCallback((_) {
        _publishScheduled = false;
        _publishNow();
      });
      return;
    }
    _publishNow();
  }

  void _publishNow() {
    if (_disposed) return;
    final layer = activeLayer;
    final node = layer?.focusedNode;
    final canConfirm = node?.onConfirm != null || node?.textFocus != null;
    focusInfo.value = NavFocusInfo(
      label: node?.label,
      color: node?.color,
      canConfirm: canConfirm,
      confirmLabel: canConfirm ? node?.confirmLabel : null,
      hasOptions: node?.onOptions != null,
      modal: layer?.modal ?? false,
    );
  }

  /// Refresh the published focus info after a node's label or actions change.
  void nodeChanged(NavNode node) {
    if (identical(node.layer, activeLayer) &&
        node.layer?.focusedId == node.id) {
      _publish();
    }
  }

  // ---------- Commands ----------

  /// Root handlers run when the active layer does not use a command (back,
  /// tabs, search). The last one added wins.
  void addRootHandler(NavCommandHandler handler) => _rootHandlers.add(handler);
  void removeRootHandler(NavCommandHandler handler) =>
      _rootHandlers.remove(handler);

  /// True while a text field has keyboard focus.
  static bool get isEditingText {
    final ctx = FocusManager.instance.primaryFocus?.context;
    if (ctx == null) return false;
    return ctx.widget is EditableText ||
        ctx.findAncestorWidgetOfExactType<EditableText>() != null;
  }

  static void stopEditing() => FocusManager.instance.primaryFocus?.unfocus();

  /// Handle one command. Returns true when something used it.
  bool handle(NavCommand command) {
    if (isEditingText) {
      switch (command) {
        case NavCommand.back:
          stopEditing();
          _sound(UiSound.back);
          return true;
        case NavCommand.up || NavCommand.down:
          stopEditing();
        case NavCommand.confirm:
          stopEditing();
          activeLayer?.focusedNode?.onConfirm?.call();
          return true;
        default:
          return false;
      }
    }

    final layer = activeLayer;
    final dir = command.direction;
    if (dir != null) {
      // A layer may take directions over first (Home moves a grabbed tile).
      final moved =
          (layer?.onCommand?.call(command) ?? false) ||
          (layer != null && move(dir));
      if (moved) _sound(UiSound.navigate, generic: false);
      return moved;
    }

    final node = layer?.focusedNode;
    switch (command) {
      case NavCommand.confirm:
        if (node?.textFocus != null) {
          node!.textFocus!.requestFocus();
          _sound(UiSound.select);
          return true;
        }
        if (node?.onConfirm != null) {
          node!.onConfirm!();
          confirmed(node);
          return true;
        }
      case NavCommand.options:
        if (node?.onOptions != null) {
          node!.onOptions!();
          _sound(UiSound.select);
          return true;
        }
      default:
        break;
    }
    if (layer?.onCommand?.call(command) ?? false) {
      _commandSound(command);
      return true;
    }
    if (layer != null && layer.modal) {
      return command == NavCommand.back ? false : true;
    }
    for (final h in _rootHandlers.reversed) {
      if (h(command)) {
        _commandSound(command);
        return true;
      }
    }
    return false;
  }

  /// The generic sound of a command a layer or the root used. Tabs sound
  /// from the shell (`UiSounds.shellChanged`), whatever changed the tab.
  void _commandSound(NavCommand command) {
    switch (command) {
      case NavCommand.back:
        _sound(UiSound.back);
      case NavCommand.letterPrev || NavCommand.letterNext:
        _sound(UiSound.navigate);
      case NavCommand.tabPrev || NavCommand.tabNext:
        break;
      default:
        _sound(UiSound.select);
    }
  }

  /// Move focus in [dir] within the active layer. Returns true if it moved.
  bool move(NavDirection dir) {
    final layer = activeLayer;
    if (layer == null) return false;
    final candidates = _candidates(layer).toList();
    if (candidates.isEmpty) return false;
    final current = layer.focusedNode;
    NavCandidate? from = current?.candidate();
    if (from == null) {
      final last = layer.lastRect;
      if (last == null) {
        final first = firstInReadingOrder(candidates);
        if (first == null) return false;
        _setFocus(
          layer,
          layer.nodes[first.id]!,
          reveal: true,
          source: FocusSource.user,
        );
        return true;
      }
      from = NavCandidate('\u0000ghost', last, group: current?.group);
    }
    final next = findNext(
      from: from,
      dir: dir,
      candidates: candidates,
      rules: layer.groups,
      groupMemory: layer.groupMemory,
    );
    if (next == null) return false;
    _setFocus(
      layer,
      layer.nodes[next]!,
      reveal: true,
      source: FocusSource.user,
    );
    return true;
  }

  bool _disposed = false;

  void dispose() {
    _disposed = true;
    focusInfo.dispose();
  }
}
