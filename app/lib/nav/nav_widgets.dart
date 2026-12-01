import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../src/rust/api/theme.dart' show FocusStyleToken;
import '../theme/tokens.dart';
import 'nav_controller.dart';

export 'nav_controller.dart';

/// Provides the [NavController] to the widget tree.
class NavRoot extends InheritedWidget {
  const NavRoot({super.key, required this.controller, required super.child});

  final NavController controller;

  static NavController of(BuildContext context) {
    final root = context.getInheritedWidgetOfExactType<NavRoot>();
    assert(root != null, 'No NavRoot above $context');
    return root!.controller;
  }

  @override
  bool updateShouldNotify(NavRoot oldWidget) =>
      controller != oldWidget.controller;
}

/// A page or dialog: a layer of focusables that navigate among themselves and
/// remember their last focus under [scopeId].
class NavScope extends StatefulWidget {
  const NavScope({
    super.key,
    required this.scopeId,
    required this.child,
    this.modal = false,
    this.remember = true,
    this.groups = const {},
    this.onCommand,
  });

  final String scopeId;
  final bool modal;

  /// Remember the last focus under [scopeId]. Dialogs turn this off so their
  /// default focus applies every time.
  final bool remember;
  final Map<String, NavGroupRules> groups;
  final NavCommandHandler? onCommand;
  final Widget child;

  static NavLayer? layerOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_NavScopeMarker>()?.layer;

  @override
  State<NavScope> createState() => _NavScopeState();
}

class _NavScopeState extends State<NavScope> {
  late final NavController _controller;
  late final NavLayer _layer;

  @override
  void initState() {
    super.initState();
    _controller = NavRoot.of(context);
    _layer =
        _controller.pushLayer(
            widget.scopeId,
            modal: widget.modal,
            remember: widget.remember,
          )
          ..groups = widget.groups
          ..onCommand = widget.onCommand;
  }

  @override
  void didUpdateWidget(NavScope oldWidget) {
    super.didUpdateWidget(oldWidget);
    _layer
      ..groups = widget.groups
      ..onCommand = widget.onCommand;
  }

  @override
  void dispose() {
    _controller.removeLayer(_layer);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      _NavScopeMarker(layer: _layer, child: widget.child);
}

class _NavScopeMarker extends InheritedWidget {
  const _NavScopeMarker({required this.layer, required super.child});

  final NavLayer layer;

  @override
  bool updateShouldNotify(_NavScopeMarker oldWidget) =>
      layer != oldWidget.layer;
}

/// Keeps the focused item on screen when [child] changes size. Content that
/// grows after focus landed (a card that appears once a check finishes) can
/// push the focused button out of its scroll view while the hints still say
/// what it does; this scrolls it back into view once the frame is done. Wrap
/// a scroll view's child with it. Only a size change reveals, so scrolling
/// away by hand is never undone.
class NavKeepFocusVisible extends StatelessWidget {
  const NavKeepFocusVisible({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return NotificationListener<SizeChangedLayoutNotification>(
      onNotification: (_) {
        SchedulerBinding.instance.addPostFrameCallback((_) {
          if (context.mounted) NavRoot.of(context).focusedNode?.reveal();
        });
        return true;
      },
      child: SizeChangedLayoutNotifier(child: child),
    );
  }
}

/// Registers a root command handler (back, tabs, search) while mounted.
class NavCommandListener extends StatefulWidget {
  const NavCommandListener({
    super.key,
    required this.onCommand,
    required this.child,
  });

  final NavCommandHandler onCommand;
  final Widget child;

  @override
  State<NavCommandListener> createState() => _NavCommandListenerState();
}

class _NavCommandListenerState extends State<NavCommandListener> {
  late final NavController _controller;

  bool _handle(NavCommand c) => widget.onCommand(c);

  @override
  void initState() {
    super.initState();
    _controller = NavRoot.of(context);
    _controller.addRootHandler(_handle);
  }

  @override
  void dispose() {
    _controller.removeRootHandler(_handle);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

/// A focusable. When focused it scales up on the focus spring (05 §5.8:
/// `spring.snappy`, 1.08) with the focus ring and glow, drawn in an overlay
/// layer above its neighbours so nothing reflows (design 05 §5.6). With
/// reduce motion on, the ring and glow crossfade in and nothing scales.
///
/// Screen readers (05 §5.10) see one node per focusable: [semanticLabel]
/// (else [label]) says what it is, the role follows what it does (a button
/// when it confirms, [selected] for tabs and one-of-many choices,
/// [toggled] for chips and switches), and Options is a custom action. The
/// child's own semantics are left out when there is a label, so a tile's
/// art and captions are not read twice; text fields keep theirs.
class NavFocusable extends StatefulWidget {
  const NavFocusable({
    super.key,
    required this.id,
    required this.child,
    this.group,
    this.label,
    this.color,
    this.confirmLabel,
    this.onConfirm,
    this.onOptions,
    this.autofocus = false,
    this.focusScale,
    this.radius,
    this.continuous = false,
    this.raise = true,
    this.textFocus,
    this.handleTaps = true,
    this.revealMargin = 28,
    this.onFocusChange,
    this.confirmSound,
    this.semanticLabel,
    this.semanticValue,
    this.selected,
    this.toggled,
    this.enabled,
    this.excludeChildSemantics,
  });

  final String id;
  final String? group;

  /// What the item is, short: the focus pill shows it ("Lantern Keep"),
  /// and screen readers read it unless [semanticLabel] says more.
  final String? label;

  /// The full label for screen readers ("Lantern Keep, NES, installed,
  /// favourite"); defaults to [label].
  final String? semanticLabel;

  /// A value read after the label ("40 percent", "English").
  final String? semanticValue;

  /// Tabs and one-of-many choices: whether this one is chosen.
  final bool? selected;

  /// Chips and switches: on or off.
  final bool? toggled;

  /// False for a control that does nothing now (a disabled button): screen
  /// readers say it is unavailable. Null: not a control that can be
  /// disabled.
  final bool? enabled;

  /// Leave the child's semantics out. Defaults to true when the item has a
  /// label and is not a text field.
  final bool? excludeChildSemantics;
  final Color? color;
  final String? confirmLabel;
  final VoidCallback? onConfirm;
  final VoidCallback? onOptions;
  final bool autofocus;

  /// How much the item grows when focused; defaults to the theme's (1.08).
  final double? focusScale;

  /// The item's corner radius, which the ring follows; defaults to the
  /// theme's `md` radius.
  final double? radius;

  /// The item has continuous (superellipse) corners: squircle tiles.
  final bool continuous;

  /// Draw the focused state in an overlay above neighbours. Turn off for
  /// stateful children (text fields) that must not be built twice.
  final bool raise;
  final FocusNode? textFocus;
  final bool handleTaps;
  final double revealMargin;

  /// Called when this node gains or loses visible focus.
  final ValueChanged<bool>? onFocusChange;

  /// The sound confirming makes (a toggle, a folder); null is `select`.
  final UiSound? confirmSound;
  final Widget child;

  @override
  State<NavFocusable> createState() => _NavFocusableState();
}

class _NavFocusableState extends State<NavFocusable>
    with SingleTickerProviderStateMixin {
  late final NavNode _node = NavNode(id: widget.id);
  late final AnimationController _anim = AnimationController.unbounded(
    vsync: this,
  );
  final OverlayPortalController _portal = OverlayPortalController();
  NavController? _controller;
  NavLayer? _layer;
  bool _syncScheduled = false;
  bool _shownFocused = false;
  bool _disposed = false;

  @override
  void initState() {
    super.initState();
    _node.rectOf = _rect;
    _node.reveal = _reveal;
    _node.focused.addListener(_onFocusChanged);
    _anim.addListener(_onAnimTick);
    widget.textFocus?.addListener(_onTextFocus);
    _applyWidget();
  }

  /// A tap into a text field moves nav focus there too.
  void _onTextFocus() {
    if (widget.textFocus?.hasFocus ?? false) {
      _controller?.focusNode(_node, reveal: false);
    }
  }

  void _applyWidget() {
    _node
      ..group = widget.group
      ..label = widget.label
      ..color = widget.color
      ..confirmLabel = widget.confirmLabel
      ..onConfirm = widget.onConfirm
      ..onOptions = widget.onOptions
      ..confirmSound = widget.confirmSound
      ..autofocus = widget.autofocus
      ..textFocus = widget.textFocus;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _controller ??= NavRoot.of(context);
    final layer = NavScope.layerOf(context);
    if (!identical(layer, _layer)) {
      if (_layer != null) _controller!.unregister(_node);
      _layer = layer;
      if (layer != null) _controller!.register(layer, _node);
    }
  }

  @override
  void didUpdateWidget(NavFocusable oldWidget) {
    super.didUpdateWidget(oldWidget);
    _applyWidget();
    if (oldWidget.textFocus != widget.textFocus) {
      oldWidget.textFocus?.removeListener(_onTextFocus);
      widget.textFocus?.addListener(_onTextFocus);
    }
    if (oldWidget.id != widget.id) {
      _controller?.rekey(_node, widget.id);
    } else if (oldWidget.label != widget.label ||
        oldWidget.color != widget.color ||
        oldWidget.confirmLabel != widget.confirmLabel ||
        (oldWidget.onOptions == null) != (widget.onOptions == null)) {
      _controller?.nodeChanged(_node);
    }
  }

  @override
  void dispose() {
    _disposed = true;
    _controller?.unregister(_node);
    widget.textFocus?.removeListener(_onTextFocus);
    _node.focused.removeListener(_onFocusChanged);
    _anim.dispose();
    super.dispose();
  }

  Rect? _rect() {
    if (!mounted || _disposed) return null;
    final ro = context.findRenderObject();
    if (ro is! RenderBox || !ro.attached || !ro.hasSize) return null;
    return ro.localToGlobal(Offset.zero) & ro.size;
  }

  void _reveal() {
    if (!mounted || _disposed) return;
    final ro = context.findRenderObject();
    if (ro is! RenderBox || !ro.attached || !ro.hasSize) return;
    final motion = context.motion;
    ro.showOnScreen(
      rect: (Offset.zero & ro.size).inflate(widget.revealMargin),
      duration: motion.medium,
      curve: motion.curve,
    );
  }

  /// Focus can change while the tree is being built (a layer opening or a
  /// node registering), so visual updates wait for the frame to finish.
  void _onFocusChanged() {
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      if (_syncScheduled) return;
      _syncScheduled = true;
      SchedulerBinding.instance.addPostFrameCallback((_) {
        _syncScheduled = false;
        if (mounted) _syncFocus();
      });
      SchedulerBinding.instance.ensureVisualUpdate();
      return;
    }
    _syncFocus();
  }

  void _syncFocus() {
    final focused = _node.focused.value;
    if (focused == _shownFocused) return;
    _shownFocused = focused;
    widget.onFocusChange?.call(focused);
    if (focused && widget.raise && !_portal.isShowing) _portal.show();
    final motion = context.motion;
    if (context.reduceMotion) {
      // Only crossfades (05 §5.8): the ring and glow fade, nothing grows.
      _anim.animateTo(
        focused ? 1 : 0,
        duration: motion.fast,
        curve: Curves.linear,
      );
    } else {
      _anim.animateWith(
        SpringSimulation(
          motion.focus,
          _anim.value,
          focused ? 1 : 0,
          _anim.velocity,
        ),
      );
    }
    setState(() {});
  }

  void _onAnimTick() {
    // Keep the raised copy until the shrink has nearly finished, so the tile
    // never dips under its neighbours mid-animation.
    if (!_shownFocused && _portal.isShowing && _anim.value < 0.04) {
      // Rebuild too: the in-place copy is hidden while the raised one shows.
      setState(_portal.hide);
    }
  }

  void _hover() {
    if (!_shownFocused) _controller?.focusNode(_node, reveal: false);
  }

  void _tap() {
    _controller?.focusNode(_node, reveal: false);
    widget.onConfirm?.call();
    _controller?.confirmed(_node);
  }

  void _options() {
    _controller?.focusNode(_node, reveal: false);
    widget.onOptions?.call();
  }

  Widget _decorated(Widget child) {
    return AnimatedBuilder(
      animation: _anim,
      child: child,
      builder: (context, child) {
        final c = context.rd;
        final tokens = context.tokens;
        final focus = tokens.focus;
        final t = _anim.value;
        final strength = t.clamp(0.0, 1.0);
        final grow = context.reduceMotion
            ? 1.0
            : (widget.focusScale ?? focus.scale);
        final radius = widget.radius ?? tokens.radii.md;
        final ring = _RingSpec(
          radius: radius,
          continuous: widget.continuous,
          width: focus.width,
          gap: focus.gap,
        );
        return Transform.scale(
          scale: 1 + (grow - 1) * t,
          child: CustomPaint(
            painter: _GlowPainter(
              ring: ring,
              strength: strength,
              color: c.focusGlow,
              blurRadius: focus.glowRadius,
            ),
            foregroundPainter: focus.style == FocusStyleToken.glow
                ? null
                : _RingPainter(
                    ring: ring,
                    strength: strength,
                    gradient: c.focus,
                    corners: focus.style == FocusStyleToken.corners,
                  ),
            child: child,
          ),
        );
      },
    );
  }

  Rect? _clipFor(RenderBox overlayBox) {
    Rect? clip;
    var state = context.findAncestorStateOfType<ScrollableState>();
    const margin = 48.0;
    while (state != null) {
      final box = state.context.findRenderObject();
      if (box is RenderBox && box.attached && box.hasSize) {
        final r = MatrixUtils.transformRect(
          box.getTransformTo(overlayBox),
          Offset.zero & box.size,
        );
        final vertical =
            axisDirectionToAxis(state.axisDirection) == Axis.vertical;
        final inflated = vertical
            ? Rect.fromLTRB(r.left - margin, r.top, r.right + margin, r.bottom)
            : Rect.fromLTRB(r.left, r.top - margin, r.right, r.bottom + margin);
        clip = clip == null ? inflated : clip.intersect(inflated);
      }
      state = state.context.findAncestorStateOfType<ScrollableState>();
    }
    return clip;
  }

  Widget _semantics(BuildContext context, Widget child) {
    final label = widget.semanticLabel ?? widget.label;
    final exclude =
        widget.excludeChildSemantics ??
        (label != null && widget.textFocus == null);
    final confirm = widget.onConfirm;
    final options = widget.onOptions;
    return Semantics(
      container: true,
      excludeSemantics: exclude,
      label: label,
      value: widget.semanticValue,
      button:
          (confirm != null || widget.enabled == false) && widget.toggled == null
          ? true
          : null,
      enabled: widget.enabled,
      selected: widget.selected,
      toggled: widget.toggled,
      focusable: true,
      focused: _shownFocused,
      // The child's gestures are left out with its semantics, so the
      // actions are given here.
      onTap: exclude && confirm != null ? _tap : null,
      onLongPress: exclude && options != null ? _options : null,
      customSemanticsActions: options == null
          ? null
          : {
              CustomSemanticsAction(label: context.l10n.a11yOptionsAction):
                  _options,
            },
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) {
    final raisedNow = widget.raise && _portal.isShowing;
    Widget inPlace = raisedNow
        ? Opacity(opacity: 0, alwaysIncludeSemantics: true, child: widget.child)
        : _decorated(widget.child);

    if (widget.handleTaps) {
      inPlace = GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: widget.onConfirm == null
            ? () => _controller?.focusNode(_node, reveal: false)
            : _tap,
        onSecondaryTap: widget.onOptions == null ? null : _options,
        onLongPress: widget.onOptions == null ? null : _options,
        child: inPlace,
      );
    }
    inPlace = MouseRegion(
      cursor: widget.onConfirm != null
          ? SystemMouseCursors.click
          : MouseCursor.defer,
      onHover: (_) => _hover(),
      child: inPlace,
    );
    inPlace = _semantics(context, inPlace);
    if (!widget.raise) return inPlace;

    return OverlayPortal.overlayChildLayoutBuilder(
      controller: _portal,
      overlayChildBuilder: (overlayContext, info) {
        final rect = MatrixUtils.transformRect(
          info.childPaintTransform,
          Offset.zero & info.childSize,
        );
        final overlayBox = Overlay.of(overlayContext).context
            .findRenderObject();
        final clip = overlayBox is RenderBox ? _clipFor(overlayBox) : null;
        if (clip != null && (clip.isEmpty || !clip.overlaps(rect))) {
          return const SizedBox.shrink();
        }
        // Laid out at the item's own size and drawn with its transform, so
        // an item a FittedBox scales down (large text, 05 §5.10) is not
        // squeezed into its scaled rectangle.
        final raised = Positioned(
          left: 0,
          top: 0,
          child: Transform(
            transform: info.childPaintTransform,
            child: SizedBox.fromSize(
              size: info.childSize,
              child: MouseRegion(
                cursor: widget.onConfirm != null
                    ? SystemMouseCursors.click
                    : MouseCursor.defer,
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: widget.handleTaps
                      ? (widget.onConfirm == null ? null : _tap)
                      : null,
                  onSecondaryTap: widget.onOptions == null ? null : _options,
                  onLongPress: widget.onOptions == null ? null : _options,
                  // The copy drawn above the neighbours is for the eye only;
                  // screen readers read the item in place.
                  child: ExcludeSemantics(child: _decorated(widget.child)),
                ),
              ),
            ),
          ),
        );
        if (clip == null) return raised;
        return Positioned.fill(
          child: ClipRect(
            clipper: _FixedClipper(clip),
            child: Stack(clipBehavior: Clip.none, children: [raised]),
          ),
        );
      },
      child: inPlace,
    );
  }
}

class _FixedClipper extends CustomClipper<Rect> {
  const _FixedClipper(this.rect);

  final Rect rect;

  @override
  Rect getClip(Size size) => rect;

  @override
  bool shouldReclip(_FixedClipper oldClipper) => oldClipper.rect != rect;
}

/// The outline the focus visuals follow: the item's own, grown by the gap.
@immutable
class _RingSpec {
  const _RingSpec({
    required this.radius,
    required this.continuous,
    required this.width,
    required this.gap,
  });

  final double radius;
  final bool continuous;
  final double width;
  final double gap;

  /// The ring's centre line around an item of [size].
  Rect rectFor(Size size) => (Offset.zero & size).inflate(gap + width / 2);
  double get ringRadius => radius + gap + width / 2;

  Path path(Rect rect, double r) {
    final radius = Radius.circular(math.max(0, r));
    return continuous
        ? (Path()
            ..addRSuperellipse(RSuperellipse.fromRectAndRadius(rect, radius)))
        : (Path()..addRRect(RRect.fromRectAndRadius(rect, radius)));
  }

  @override
  bool operator ==(Object other) =>
      other is _RingSpec &&
      other.radius == radius &&
      other.continuous == continuous &&
      other.width == width &&
      other.gap == gap;

  @override
  int get hashCode => Object.hash(radius, continuous, width, gap);
}

class _GlowPainter extends CustomPainter {
  const _GlowPainter({
    required this.ring,
    required this.strength,
    required this.color,
    required this.blurRadius,
  });

  final _RingSpec ring;
  final double strength;
  final Color color;
  final double blurRadius;

  @override
  void paint(Canvas canvas, Size size) {
    if (strength <= 0.01 || color.a == 0) return;
    final paint = Paint()
      ..color = color.withValues(alpha: color.a * strength)
      ..maskFilter = MaskFilter.blur(
        BlurStyle.normal,
        Shadow.convertRadiusToSigma(blurRadius),
      );
    canvas.drawPath(
      ring
          .path(Offset.zero & size, ring.radius)
          .shift(Offset(0, blurRadius / 3)),
      paint,
    );
  }

  @override
  bool shouldRepaint(_GlowPainter old) =>
      old.strength != strength ||
      old.color != color ||
      old.ring != ring ||
      old.blurRadius != blurRadius;
}

class _RingPainter extends CustomPainter {
  const _RingPainter({
    required this.ring,
    required this.strength,
    required this.gradient,
    required this.corners,
  });

  final _RingSpec ring;
  final double strength;
  final Gradient gradient;

  /// Only the four corners (focus style `corners`).
  final bool corners;

  @override
  void paint(Canvas canvas, Size size) {
    if (strength <= 0.01 || ring.width <= 0) return;
    final rect = ring.rectFor(size);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = ring.width
      ..strokeCap = StrokeCap.round
      ..shader = gradient.createShader(rect);
    canvas.saveLayer(
      rect.inflate(ring.width),
      Paint()..color = Color.fromRGBO(0, 0, 0, strength),
    );
    final path = ring.path(rect, ring.ringRadius);
    if (corners) {
      // Each corner's arc plus a short run along both sides.
      final reach = math.min(
        rect.shortestSide / 2,
        ring.ringRadius + rect.shortestSide * 0.12,
      );
      for (final metric in path.computeMetrics()) {
        final length = metric.length;
        // The outline starts at the top left corner's end and runs clockwise;
        // corners sit around each quarter of the way.
        for (var k = 0; k < 4; k++) {
          final centre = _cornerAt(rect, k, metric);
          final from = (centre - reach) % length;
          final to = (centre + reach) % length;
          if (from < to) {
            canvas.drawPath(metric.extractPath(from, to), paint);
          } else {
            canvas.drawPath(metric.extractPath(from, length), paint);
            canvas.drawPath(metric.extractPath(0, to), paint);
          }
        }
      }
    } else {
      canvas.drawPath(path, paint);
    }
    canvas.restore();
  }

  /// The distance along [metric] closest to corner [k] of [rect]
  /// (0 top left, then clockwise).
  static double _cornerAt(Rect rect, int k, ui.PathMetric metric) {
    final target = [
      rect.topLeft,
      rect.topRight,
      rect.bottomRight,
      rect.bottomLeft,
    ][k];
    var best = 0.0;
    var bestDistance = double.infinity;
    const steps = 96;
    for (var i = 0; i < steps; i++) {
      final at = metric.length * i / steps;
      final pos = metric.getTangentForOffset(at)?.position;
      if (pos == null) continue;
      final d = (pos - target).distanceSquared;
      if (d < bestDistance) {
        bestDistance = d;
        best = at;
      }
    }
    return best;
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.strength != strength ||
      old.ring != ring ||
      old.gradient != gradient ||
      old.corners != corners;
}
