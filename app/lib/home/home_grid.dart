import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'home_geometry.dart';
import 'home_tiles.dart';

/// Home's grid (design 05 §5.2): the core's layout drawn on cells that
/// scroll horizontally, continuously or a page at a time.
///
/// In edit mode, tiles can be dragged with touch (long press, then move) or
/// the mouse (press and move); the cell under a dragged tile goes to the
/// core as a Move, and the other tiles move aside as the new layout comes
/// back. With the controller, the page moves a grabbed tile instead.
class HomeGrid extends ConsumerStatefulWidget {
  const HomeGrid({
    super.key,
    required this.layout,
    required this.onOpen,
    required this.onOptions,
    required this.onDragTo,
    this.editing = false,
    this.grabbed,
  });

  final HomeLayoutModel layout;
  final bool editing;

  /// The tile the controller is moving.
  final String? grabbed;

  /// What A does on a tile; null when nothing.
  final VoidCallback? Function(HomeTile tile) onOpen;
  final void Function(HomeTile tile) onOptions;

  /// A dragged tile's top-left cell changed. [continues] is false for the
  /// first move of a drag (a new undo step) and true after it.
  final void Function(HomeTile tile, int col, int row, bool continues) onDragTo;

  @override
  ConsumerState<HomeGrid> createState() => _HomeGridState();
}

/// A pointer held on a tile in edit mode.
class _Press {
  _Press(this.pointer, this.tile, this.start, this.grabOffset, this.kind);

  final int pointer;
  final HomeTile tile;
  final Offset start;

  /// Where the pointer is inside the tile.
  final Offset grabOffset;
  final PointerDeviceKind kind;
  bool dragging = false;
  bool sent = false;

  /// The pointer, in content coordinates.
  Offset? current;
  ({int col, int row})? lastCell;
}

class _HomeGridState extends ConsumerState<HomeGrid> {
  final ScrollController _scroll = ScrollController();
  final GlobalKey _viewportKey = GlobalKey();
  final GlobalKey _contentKey = GlobalKey();
  HomeGeometry? _geometry;
  _Press? _press;
  bool _routed = false;

  @override
  void initState() {
    super.initState();
    _route(widget.editing);
  }

  @override
  void didUpdateWidget(HomeGrid old) {
    super.didUpdateWidget(old);
    _route(widget.editing);
    if (!widget.editing) _press = null;
    // A grabbed tile that moved: bring it into view once it has slid there.
    final id = widget.grabbed;
    if (id != null) {
      HomeTile? find(HomeLayoutModel l) =>
          l.tiles.where((t) => t.id == id).firstOrNull;
      final before = find(old.layout);
      final after = find(widget.layout);
      if (after != null &&
          (before?.col != after.col || before?.row != after.row)) {
        final nav = NavRoot.of(context);
        Future.delayed(context.motion.medium, () {
          if (mounted) nav.focusedNode?.reveal();
        });
      }
    }
  }

  @override
  void dispose() {
    _route(false);
    _scroll.dispose();
    super.dispose();
  }

  /// Pointer events are watched globally in edit mode: a focused tile is
  /// drawn raised in an overlay, outside this widget's hit testing.
  void _route(bool on) {
    if (on == _routed) return;
    _routed = on;
    final router = GestureBinding.instance.pointerRouter;
    if (on) {
      router.addGlobalRoute(_onPointer);
    } else {
      router.removeGlobalRoute(_onPointer);
    }
  }

  RenderBox? _box(GlobalKey key) {
    final ro = key.currentContext?.findRenderObject();
    return ro is RenderBox && ro.attached && ro.hasSize ? ro : null;
  }

  /// A global position in content coordinates; null outside the viewport
  /// when [inside] is set.
  Offset? _content(Offset global, {bool inside = false}) {
    final viewport = _box(_viewportKey);
    final content = _box(_contentKey);
    if (viewport == null || content == null) return null;
    if (inside &&
        !(viewport.localToGlobal(Offset.zero) & viewport.size).contains(
          global,
        )) {
      return null;
    }
    return content.globalToLocal(global);
  }

  void _onPointer(PointerEvent e) {
    if (!mounted || !widget.editing) return;
    final press = _press;
    if (e is PointerDownEvent) {
      if (press != null || e.buttons != kPrimaryButton) return;
      if (NavRoot.of(context).hasModal) return;
      final g = _geometry;
      final local = _content(e.position, inside: true);
      if (g == null || local == null) return;
      final tile = g.tileAt(widget.layout.tiles, local);
      if (tile == null) return;
      _press = _Press(
        e.pointer,
        tile,
        e.position,
        local - g.tileRect(tile).topLeft,
        e.kind,
      );
      return;
    }
    if (press == null || e.pointer != press.pointer) return;
    if (e is PointerMoveEvent) {
      if (!press.dragging) {
        final moved = (e.position - press.start).distance;
        if (press.kind == PointerDeviceKind.mouse && moved > kTouchSlop / 2) {
          _beginDrag();
        } else if (moved > kTouchSlop) {
          // A touch that moves before the long press is a scroll.
          _press = null;
          return;
        }
      }
      if (press.dragging) _dragTo(e.position);
    } else if (e is PointerUpEvent || e is PointerCancelEvent) {
      setState(() => _press = null);
    }
  }

  void _beginDrag() {
    final press = _press;
    if (press == null || press.dragging) return;
    NavRoot.of(context).focusId(homeNavId(press.tile.id), reveal: false);
    setState(() {
      press.dragging = true;
      press.lastCell = (col: press.tile.col, row: press.tile.row);
      press.current =
          press.grabOffset + _geometry!.tileRect(press.tile).topLeft;
    });
  }

  void _dragTo(Offset global) {
    final press = _press;
    final g = _geometry;
    final local = _content(global);
    if (press == null || g == null || local == null) return;
    setState(() => press.current = local);
    final cell = g.cellAt(local - press.grabOffset);
    if (cell != press.lastCell) {
      press.lastCell = cell;
      widget.onDragTo(press.tile, cell.col, cell.row, press.sent);
      press.sent = true;
    }
    _autoScroll(global);
  }

  /// Near a side of the viewport, a drag scrolls that way.
  void _autoScroll(Offset global) {
    final viewport = _box(_viewportKey);
    if (viewport == null || !_scroll.hasClients) return;
    final x = viewport.globalToLocal(global).dx;
    const edge = 56.0;
    final delta = x < edge
        ? -12.0
        : x > viewport.size.width - edge
        ? 12.0
        : 0.0;
    if (delta == 0) return;
    final p = _scroll.position;
    _scroll.jumpTo(
      (p.pixels + delta).clamp(p.minScrollExtent, p.maxScrollExtent),
    );
  }

  /// Options from X, a right-click or a long press. A long press on a tile
  /// in edit mode starts a drag instead.
  void _options(HomeTile tile) {
    final press = _press;
    if (widget.editing &&
        press != null &&
        press.tile.id == tile.id &&
        !press.dragging) {
      _beginDrag();
      return;
    }
    widget.onOptions(tile);
  }

  @override
  Widget build(BuildContext context) {
    final motion = context.motion;
    return LayoutBuilder(
      builder: (context, constraints) {
        final viewport = Size(constraints.maxWidth, constraints.maxHeight);
        final g = HomeGeometry.of(
          widget.layout,
          viewport,
          editing: widget.editing,
        );
        _geometry = g;
        final press = _press;
        final dragged = press != null && press.dragging ? press : null;
        final tiles = [...widget.layout.tiles];
        // The dragged tile paints above the others.
        if (dragged != null) {
          tiles.sort(
            (a, b) =>
                (a.id == dragged.tile.id ? 1 : 0) -
                (b.id == dragged.tile.id ? 1 : 0),
          );
        }
        final children = <Widget>[
          if (widget.editing)
            Positioned.fill(
              child: CustomPaint(
                painter: _CellsPainter(
                  g,
                  context.rd.tileBorder,
                  context.tokens.layout.tileRadius(g.cell),
                ),
              ),
            ),
          for (final t in tiles)
            _positioned(
              g,
              t,
              dragged: dragged?.tile.id == t.id ? dragged : null,
              duration: motion.medium,
              curve: motion.curve,
            ),
        ];
        return Stack(
          children: [
            SizedBox(
              key: _viewportKey,
              width: viewport.width,
              height: viewport.height,
              child: SingleChildScrollView(
                key: const PageStorageKey('home/grid'),
                controller: _scroll,
                scrollDirection: Axis.horizontal,
                physics: g.paged ? const _PagePhysics() : null,
                child: SizedBox(
                  key: _contentKey,
                  width: math.max(g.contentWidth, viewport.width),
                  height: viewport.height,
                  child: Stack(clipBehavior: Clip.none, children: children),
                ),
              ),
            ),
            if (g.paged && g.pages > 1)
              Positioned(
                left: 0,
                right: 0,
                bottom: RdSpace.xs,
                child: _PageDots(controller: _scroll, pages: g.pages),
              ),
          ],
        );
      },
    );
  }

  Widget _positioned(
    HomeGeometry g,
    HomeTile t, {
    required _Press? dragged,
    required Duration duration,
    required Curve curve,
  }) {
    var rect = g.tileRect(t);
    final current = dragged?.current;
    if (dragged != null && current != null) {
      // A dragged tile follows the pointer.
      rect = (current - dragged.grabOffset) & rect.size;
    }
    final grabbed = widget.grabbed == t.id || dragged != null;
    return AnimatedPositioned(
      key: ValueKey(t.id),
      duration: dragged == null ? duration : Duration.zero,
      curve: curve,
      left: rect.left,
      top: rect.top,
      width: rect.width,
      height: rect.height,
      child: _RevealArea(
        // In Page Mode, revealing a tile reveals its whole page, so a page
        // scroll always lands on a page.
        area: g.paged ? g.pageRect(t.col).shift(-g.tileRect(t).topLeft) : null,
        child: HomeTileView(
          tile: t,
          cellSide: g.cell,
          editing: widget.editing,
          grabbed: grabbed,
          onOpen: widget.onOpen(t),
          onOptions: () => _options(t),
        ),
      ),
    );
  }
}

/// Page snapping that still lets focus scroll the grid: plain
/// [PageScrollPhysics] turns implicit scrolling off, so a focused tile on
/// another page would stay out of view. Reveals always ask for a whole page
/// ([_RevealArea]), so they land on a page too.
class _PagePhysics extends PageScrollPhysics {
  const _PagePhysics({super.parent});

  @override
  _PagePhysics applyTo(ScrollPhysics? ancestor) =>
      _PagePhysics(parent: buildParent(ancestor));

  @override
  bool get allowImplicitScrolling => true;
}

/// Faint outlines of the cells, in edit mode.
class _CellsPainter extends CustomPainter {
  _CellsPainter(this.g, this.color, this.radius);

  final HomeGeometry g;
  final Color color;
  final double radius;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.2
      ..color = color;
    for (var col = 0; col < g.columns; col++) {
      for (var row = 0; row < g.rows; row++) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            g.rect(col, row, 1, 1).deflate(2),
            Radius.circular(radius),
          ),
          paint,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_CellsPainter old) =>
      old.g != g || old.color != color || old.radius != radius;
}

/// Reveals [area] (in its own coordinates) instead of whatever a descendant
/// asks to show.
class _RevealArea extends SingleChildRenderObjectWidget {
  const _RevealArea({required this.area, required super.child});

  final Rect? area;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderRevealArea()..area = area;

  @override
  void updateRenderObject(BuildContext context, _RenderRevealArea ro) =>
      ro.area = area;
}

class _RenderRevealArea extends RenderProxyBox {
  Rect? area;

  @override
  void showOnScreen({
    RenderObject? descendant,
    Rect? rect,
    Duration duration = Duration.zero,
    Curve curve = Curves.ease,
  }) {
    final a = area;
    if (a == null) {
      super.showOnScreen(
        descendant: descendant,
        rect: rect,
        duration: duration,
        curve: curve,
      );
    } else {
      super.showOnScreen(rect: a, duration: duration, curve: curve);
    }
  }
}

/// Which page Page Mode is on.
class _PageDots extends StatelessWidget {
  const _PageDots({required this.controller, required this.pages});

  final ScrollController controller;
  final int pages;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final p =
            controller.hasClients && controller.position.hasViewportDimension
            ? (controller.offset / controller.position.viewportDimension)
                  .round()
            : 0;
        return Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            for (var i = 0; i < pages; i++)
              AnimatedContainer(
                duration: context.motion.fast,
                margin: const EdgeInsets.symmetric(horizontal: 3),
                width: i == p ? 18 : 7,
                height: 7,
                decoration: BoxDecoration(
                  color: i == p ? c.accentColor : c.textFaint,
                  borderRadius: BorderRadius.circular(4),
                ),
              ),
          ],
        );
      },
    );
  }
}
