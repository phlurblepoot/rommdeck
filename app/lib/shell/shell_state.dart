import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_controller.dart';
import '../theme/appearance.dart';

/// What the shell shows beyond the pages (design 05 §5.1, §5.5): the
/// battery and network, the controller in use and its glyphs, the Sync
/// center, and the notification log behind the bell. The core decides all
/// of it (`api::shell`); this keeps the latest answer and the events'
/// updates (`EventRouter`).

// ---------- Battery and network ----------

/// Null until the first answer. Updated by `AppEvent.deviceStatusChanged`.
class DeviceStatusNotifier extends Notifier<DeviceStatus?> {
  @override
  DeviceStatus? build() {
    unawaited(_load());
    return null;
  }

  Future<void> _load() async {
    try {
      final status = await ref.read(bridgeProvider).deviceStatus();
      if (ref.mounted) state ??= status;
    } catch (_) {
      // Unknown: the status bar hides battery and network.
    }
  }

  void set(DeviceStatus status) => state = status;
}

final deviceStatusProvider =
    NotifierProvider<DeviceStatusNotifier, DeviceStatus?>(
      DeviceStatusNotifier.new,
    );

// ---------- Controller and glyphs ----------

/// The controller in use. Updated by `AppEvent.controllerChanged`.
class ControllerNotifier extends Notifier<ControllerStatus> {
  @override
  ControllerStatus build() => ref.read(bridgeProvider).controllerStatus();

  void set(ControllerStatus status) => state = status;
}

final controllerProvider =
    NotifierProvider<ControllerNotifier, ControllerStatus>(
      ControllerNotifier.new,
    );

/// The action a command stands for, to look its glyph up.
NavAction navActionFor(NavCommand command) => switch (command) {
  NavCommand.up => NavAction.up,
  NavCommand.down => NavAction.down,
  NavCommand.left => NavAction.left,
  NavCommand.right => NavAction.right,
  NavCommand.confirm => NavAction.confirm,
  NavCommand.back => NavAction.back,
  NavCommand.options => NavAction.options,
  NavCommand.search => NavAction.search,
  NavCommand.tabPrev => NavAction.tabPrev,
  NavCommand.tabNext => NavAction.tabNext,
  NavCommand.panelLeft => NavAction.panelLeft,
  NavCommand.panelRight => NavAction.panelRight,
  NavCommand.start => NavAction.start,
  NavCommand.select => NavAction.select,
  NavCommand.letterPrev => NavAction.letterPrev,
  NavCommand.letterNext => NavAction.letterNext,
};

/// Every action's glyph on the controller in use, with the Nintendo
/// layout applied (05 §5.1).
final buttonGlyphsProvider = Provider<Map<NavAction, ButtonGlyph>>((ref) {
  final family = ref.watch(controllerProvider.select((c) => c.family));
  final nintendo = ref.watch(
    appearanceProvider.select((a) => a.prefs.nintendoLayout),
  );
  final glyphs = ref
      .watch(bridgeProvider)
      .buttonGlyphs(family, nintendoLayout: nintendo);
  return {for (final g in glyphs) g.action: g};
});

// ---------- Sync center ----------

/// The Sync center (05 §5.5), reloaded whenever the status or sync state
/// changes while something shows it.
final syncOverviewProvider = FutureProvider.autoDispose<SyncOverview>((ref) {
  ref.watch(statusProvider);
  ref.watch(homeEpochProvider);
  return ref.watch(bridgeProvider).syncOverview();
});

// ---------- Notifications ----------

/// One entry of the notification centre: a toast, kept after it fades.
@immutable
class NotificationEntry {
  const NotificationEntry(this.id, this.level, this.text, this.at);

  final int id;
  final NoticeLevel level;
  final LocalizedText text;
  final DateTime at;
}

@immutable
class NotificationLog {
  const NotificationLog({this.entries = const [], this.unread = 0});

  /// Newest first, at most [NotificationLogNotifier.limit].
  final List<NotificationEntry> entries;

  /// Entries since the centre was last opened.
  final int unread;
}

/// Every toast, newest first, for the bell's notification centre.
class NotificationLogNotifier extends Notifier<NotificationLog> {
  static const limit = 50;
  int _lastSeen = -1;

  @override
  NotificationLog build() {
    ref.listen(toastProvider, (_, toasts) {
      final fresh = toasts.where((t) => t.id > _lastSeen).toList();
      if (fresh.isEmpty) return;
      _lastSeen = fresh.last.id;
      final now = DateTime.now();
      final added = [
        for (final t in fresh.reversed)
          NotificationEntry(t.id, t.level, t.text, now),
      ];
      final entries = [...added, ...state.entries];
      state = NotificationLog(
        entries: entries.length > limit ? entries.sublist(0, limit) : entries,
        unread: state.unread + added.length,
      );
    });
    return const NotificationLog();
  }

  void markRead() {
    if (state.unread == 0) return;
    state = NotificationLog(entries: state.entries);
  }

  void clear() => state = const NotificationLog();
}

final notificationLogProvider =
    NotifierProvider<NotificationLogNotifier, NotificationLog>(
      NotificationLogNotifier.new,
    );

// ---------- Extra hints ----------

/// A button hint a page adds to the shell's (e.g. Select for its quick
/// menu). Shown in the left corner, after Back and Options.
@immutable
class ShellHint {
  const ShellHint(this.command, this.label);

  final NavCommand command;
  final String label;

  @override
  bool operator ==(Object other) =>
      other is ShellHint && other.command == command && other.label == label;

  @override
  int get hashCode => Object.hash(command, label);
}

/// Hints pages add, by owner. Use [ShellHintScope] to add some while a
/// widget is mounted.
class ShellHintsNotifier extends Notifier<Map<Object, List<ShellHint>>> {
  @override
  Map<Object, List<ShellHint>> build() => const {};

  void set(Object owner, List<ShellHint> hints) {
    final now = Map.of(state)..[owner] = hints;
    state = now;
  }

  void remove(Object owner) {
    if (!state.containsKey(owner)) return;
    state = Map.of(state)..remove(owner);
  }
}

final shellHintsProvider =
    NotifierProvider<ShellHintsNotifier, Map<Object, List<ShellHint>>>(
      ShellHintsNotifier.new,
    );

/// Adds [hints] to the shell's button hints while mounted.
class ShellHintScope extends ConsumerStatefulWidget {
  const ShellHintScope({super.key, required this.hints, required this.child});

  final List<ShellHint> hints;
  final Widget child;

  @override
  ConsumerState<ShellHintScope> createState() => _ShellHintScopeState();
}

class _ShellHintScopeState extends ConsumerState<ShellHintScope> {
  late final ShellHintsNotifier _notifier = ref.read(
    shellHintsProvider.notifier,
  );

  @override
  void initState() {
    super.initState();
    Future.microtask(() {
      if (mounted) _notifier.set(this, widget.hints);
    });
  }

  @override
  void didUpdateWidget(ShellHintScope old) {
    super.didUpdateWidget(old);
    if (!listEquals(old.hints, widget.hints)) {
      Future.microtask(() {
        if (mounted) _notifier.set(this, widget.hints);
      });
    }
  }

  @override
  void dispose() {
    final notifier = _notifier;
    Future.microtask(() => notifier.remove(this));
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
