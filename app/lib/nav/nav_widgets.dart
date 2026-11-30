import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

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

/// A focusable. When focused it scales up on the snappy spring and glows, in
/// an overlay layer above its neighbours so nothing reflows (design 05 §5.6).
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
    this.focusScale = RdMotion.focusScale,
    this.radius = RdRadius.md,
    this.raise = true,
    this.textFocus,
    this.handleTaps = true,
    this.revealMargin = 28,
    this.onFocusChange,
  });

  final String id;
  final String? group;
  final String? label;
  final Color? color;
  final String? confirmLabel;
  final VoidCallback? onConfirm;
  final VoidCallback? onOptions;
  final bool autofocus;
  final double focusScale;
  final double radius;

  /// Draw the focused state in an overlay above neighbours. Turn off for
  /// stateful children (text fields) that must not be built twice.
  final bool raise;
  final FocusNode? textFocus;
  final bool handleTaps;
  final double revealMargin;

  /// Called when this node gains or loses visible focus.
  final ValueChanged<bool>? onFocusChange;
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
    ro.showOnScreen(
      rect: (Offset.zero & ro.size).inflate(widget.revealMargin),
      duration: RdMotion.medium,
      curve: RdMotion.curve,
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
    final reduce = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (focused && widget.raise && !_portal.isShowing) _portal.show();
    if (reduce) {
      _anim.value = focused ? 1 : 0;
    } else {
      _anim.animateWith(
        SpringSimulation(
          RdMotion.snappy,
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
        final t = _anim.value;
        final scale = 1 + (widget.focusScale - 1) * t;
        return Transform.scale(
          scale: scale,
          child: CustomPaint(
            painter: _GlowPainter(
              radius: widget.radius,
              strength: t.clamp(0.0, 1.0),
              color: RdAccent.glow(context.rd),
            ),
            foregroundPainter: _RingPainter(
              radius: widget.radius,
              strength: t.clamp(0.0, 1.0),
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

  @override
  Widget build(BuildContext context) {
    final raisedNow = widget.raise && _portal.isShowing;
    Widget inPlace = raisedNow
        ? Opacity(opacity: 0, child: widget.child)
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
    inPlace = Semantics(
      button: widget.onConfirm != null,
      label: widget.label,
      focused: _shownFocused,
      child: inPlace,
    );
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
        final raised = Positioned.fromRect(
          rect: rect,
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
              child: _decorated(widget.child),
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

class _GlowPainter extends CustomPainter {
  const _GlowPainter({
    required this.radius,
    required this.strength,
    required this.color,
  });

  final double radius;
  final double strength;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    if (strength <= 0.01) return;
    final rrect = RRect.fromRectAndRadius(
      Offset.zero & size,
      Radius.circular(radius),
    );
    final paint = Paint()
      ..color = color.withValues(alpha: color.a * strength)
      ..maskFilter = MaskFilter.blur(BlurStyle.normal, RdAccent.glowBlur * 0.5);
    canvas.drawRRect(rrect.shift(const Offset(0, 6)).inflate(2), paint);
  }

  @override
  bool shouldRepaint(_GlowPainter old) =>
      old.strength != strength || old.color != color || old.radius != radius;
}

class _RingPainter extends CustomPainter {
  const _RingPainter({required this.radius, required this.strength});

  final double radius;
  final double strength;

  @override
  void paint(Canvas canvas, Size size) {
    if (strength <= 0.01) return;
    final w = RdAccent.ringWidth;
    final rect = (Offset.zero & size).deflate(w / 2);
    final rrect = RRect.fromRectAndRadius(
      rect,
      Radius.circular(math.max(0, radius - w / 2)),
    );
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = w
      ..shader = RdAccent.gradient.createShader(rect)
      ..color = Color.fromRGBO(0, 0, 0, strength);
    canvas.saveLayer(
      Offset.zero & size,
      Paint()..color = Color.fromRGBO(0, 0, 0, strength),
    );
    canvas.drawRRect(rrect, paint);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.strength != strength || old.radius != radius;
}
