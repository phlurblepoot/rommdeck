import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/tile_clip.dart';
import 'library_widgets.dart';

/// The nav group of the carousel's cards.
const carouselGroup = 'carousel';

/// The carousel layout (05 §5.3, RetroHrai): a big focused card with a slow
/// 3D tilt and, when chosen, a spinning disc; smaller neighbours either
/// side; the focused game's name below. Left and right move between cards
/// and the strip glides to centre the focused one. Only the cards on screen
/// and one screen either side are built.
class GamesCarousel extends ConsumerStatefulWidget {
  const GamesCarousel({
    super.key,
    required this.query,
    required this.total,
    required this.focused,
    required this.storageId,
    this.discSpin = false,
    this.autofocus = true,
    this.jumpSlot,
  });

  /// Where the page looks for the layout on screen (L3/R3).
  final JumpSlot? jumpSlot;

  final LibraryQuery query;
  final int total;
  final ValueNotifier<GameTile?> focused;
  final String storageId;

  /// Show the focused game's disc, spinning (05 §5.8).
  final bool discSpin;
  final bool autofocus;

  @override
  ConsumerState<GamesCarousel> createState() => _GamesCarouselState();
}

class _GamesCarouselState extends ConsumerState<GamesCarousel>
    with TickerProviderStateMixin
    implements LibraryJumpTarget {
  late final ScrollController _scroll = ScrollController();

  /// One slow wobble of the focused card (05 §5.8: 3D tilt).
  late final AnimationController _tilt = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 7),
  );

  /// One turn of the disc.
  late final AnimationController _spin = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2400),
  );
  int _index = 0;
  bool _cardFocused = false;
  double _slot = 1;

  @override
  void initState() {
    super.initState();
    widget.jumpSlot?.claim(this);
  }

  @override
  void dispose() {
    widget.jumpSlot?.release(this);
    _scroll.dispose();
    _tilt.dispose();
    _spin.dispose();
    super.dispose();
  }

  /// Tilt and spin run only while a card has focus and motion is allowed
  /// (reduce motion keeps crossfades only; performance mode drops tilt).
  void _syncMotion() {
    final still = context.reduceMotion;
    final tilt = _cardFocused && !still && !context.tokens.performanceMode;
    final spin = _cardFocused && !still && widget.discSpin;
    if (tilt && !_tilt.isAnimating) {
      _tilt.repeat();
    } else if (!tilt && _tilt.isAnimating) {
      _tilt.stop();
    }
    if (spin && !_spin.isAnimating) {
      _spin.repeat();
    } else if (!spin && _spin.isAnimating) {
      _spin.stop();
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _syncMotion();
  }

  @override
  void didUpdateWidget(GamesCarousel oldWidget) {
    super.didUpdateWidget(oldWidget);
    _syncMotion();
  }

  @override
  (LibraryQuery, int)? get jumpFrom => (widget.query, _index);

  @override
  void jumpTo(int index) {
    // Later jumps start from here even before the card has focus.
    _index = index;
    _center(index);
    final pager = pagerOf(ref, widget.query);
    focusIndexWhenBuilt(
      context: context,
      index: index,
      navIdAt: (i) {
        final t = pager.itemAt(i);
        return t == null ? null : 'game:${t.id}';
      },
    );
  }

  void _center(int index) => scrollToOffset(context, _scroll, index * _slot);

  void _onFocus(int i, GameTile tile, bool on) {
    if (on) {
      _index = i;
      widget.focused.value = tile;
      _center(i);
    }
    if (on != _cardFocused || on) {
      setState(() => _cardFocused = on);
      _syncMotion();
    }
  }

  /// After a swipe settles, the centred card takes focus.
  bool _onScrollEnd(ScrollEndNotification n) {
    if (n.metrics.axis != Axis.horizontal) return false;
    final i = (_scroll.offset / _slot).round().clamp(0, widget.total - 1);
    if (i != _index) {
      final t = pagerOf(ref, widget.query).itemAt(i);
      if (t != null) NavRoot.of(context).focusId('game:${t.id}', reveal: false);
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    ref.watch(libraryPagerProvider(widget.query));
    final pager = pagerOf(ref, widget.query);
    final actions = GameActions.of(context);
    final total = widget.total;
    return LayoutBuilder(
      builder: (context, constraints) {
        final w = constraints.maxWidth;
        final h = constraints.maxHeight;
        // The focused card, and the strip's pitch: wide enough that the
        // focused card's growth never covers a neighbour.
        final infoHeight = math.min(110.0, h * 0.22);
        final cardH = math.max(
          120.0,
          math.min((h - infoHeight) * 0.8, w * 0.42 / 0.75),
        );
        final cardW = cardH * 0.75;
        final slot = cardW * 1.22;
        _slot = slot;
        final side = math.max(0.0, (w - slot) / 2);
        return Column(
          children: [
            Expanded(
              child: NotificationListener<ScrollEndNotification>(
                onNotification: _onScrollEnd,
                child: ListView.builder(
                  key: PageStorageKey('${widget.storageId}/carousel'),
                  controller: _scroll,
                  scrollDirection: Axis.horizontal,
                  physics: SnapPhysics(slot),
                  padding: EdgeInsets.symmetric(horizontal: side),
                  itemExtent: slot,
                  scrollCacheExtent: const ScrollCacheExtent.viewport(1),
                  itemCount: total,
                  itemBuilder: (context, i) {
                    pager.ensureIndex(
                      math.min(total - 1, i + kLibraryPageSize ~/ 2),
                    );
                    final tile = pager.itemAt(i);
                    return AnimatedBuilder(
                      animation: _scroll,
                      builder: (context, child) {
                        final offset = _scroll.hasClients
                            ? _scroll.offset
                            : _index * slot;
                        final d = ((i * slot - offset) / slot).abs();
                        final scale =
                            1 -
                            0.2 * math.min(d, 1) -
                            0.06 * (d - 1).clamp(0, 2);
                        return Center(
                          child: Opacity(
                            opacity: (1 - 0.3 * math.min(d, 1.5)).clamp(0, 1),
                            child: Transform.scale(scale: scale, child: child),
                          ),
                        );
                      },
                      child: SizedBox(
                        width: cardW,
                        height: cardH,
                        child: tile == null
                            ? const SkeletonTile()
                            : _CarouselCard(
                                key: ValueKey(tile.id),
                                tile: tile,
                                tilt: _tilt,
                                spin: _spin,
                                active: _cardFocused && i == _index,
                                disc: widget.discSpin,
                                autofocus: i == 0 && widget.autofocus,
                                onOpen: () => actions.openGame(tile),
                                onOptions: () => actions.options(tile),
                                onFocusChange: (on) => _onFocus(i, tile, on),
                              ),
                      ),
                    );
                  },
                ),
              ),
            ),
            SizedBox(
              height: infoHeight,
              child: ValueListenableBuilder<GameTile?>(
                valueListenable: widget.focused,
                builder: (context, tile, _) => AnimatedSwitcher(
                  duration: context.motion.medium,
                  child: tile == null
                      ? const SizedBox.shrink()
                      // A caption of fixed height: its text grows to 1.5×
                      // at most, and shrinks to fit if it must (the card
                      // gives screen readers the whole of it).
                      : MediaQuery.withClampedTextScaling(
                          maxScaleFactor: kCaptionTextScale,
                          child: _CarouselInfo(
                            key: ValueKey(tile.id),
                            tile: tile,
                          ),
                        ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

/// One card: cover art in the tile's outline. The focused one wobbles in
/// 3D and, with disc spin on, has its disc slide out and turn.
class _CarouselCard extends StatelessWidget {
  const _CarouselCard({
    super.key,
    required this.tile,
    required this.tilt,
    required this.spin,
    required this.active,
    required this.disc,
    required this.onOpen,
    required this.onOptions,
    required this.onFocusChange,
    this.autofocus = false,
  });

  final GameTile tile;
  final Animation<double> tilt;
  final Animation<double> spin;

  /// The focused card.
  final bool active;
  final bool disc;
  final VoidCallback onOpen;
  final VoidCallback onOptions;
  final ValueChanged<bool> onFocusChange;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final color = Color(tile.color);
    return LayoutBuilder(
      builder: (context, constraints) {
        final size = constraints.biggest;
        final outline = tileOutline(context, size);
        final card = NavFocusable(
          id: 'game:${tile.id}',
          group: carouselGroup,
          label: tile.name,
          semanticLabel: gameSemanticLabel(context.l10n, tile),
          color: color,
          confirmLabel: context.l10n.hintOpen,
          onConfirm: onOpen,
          onOptions: onOptions,
          autofocus: autofocus,
          radius: outline.radius,
          continuous: outline.continuous,
          // Drawn in place, so the tilt carries the focus ring with it; the
          // strip's pitch leaves room for the growth.
          raise: false,
          focusScale: context.tokens.layout.carouselFocusScale,
          onFocusChange: onFocusChange,
          child: TileClip(
            outline: outline,
            child: Stack(
              fit: StackFit.expand,
              children: [
                CoverArt(
                  name: tile.name,
                  color: color,
                  coverPath: tile.coverPath,
                  platformSlug: tile.platformSlug,
                  titleScale: 1.3,
                ),
                Positioned(
                  top: RdSpace.sm,
                  right: RdSpace.sm,
                  child: GameBadges(tile: tile),
                ),
              ],
            ),
          ),
        );
        return Stack(
          clipBehavior: Clip.none,
          children: [
            if (disc)
              AnimatedPositioned(
                duration: context.motion.slow,
                curve: Curves.easeOutBack,
                top: size.height * 0.08,
                left: active ? size.width * 0.42 : size.width * 0.06,
                width: size.height * 0.84,
                height: size.height * 0.84,
                child: AnimatedOpacity(
                  duration: context.motion.medium,
                  opacity: active ? 1 : 0,
                  child: RotationTransition(
                    turns: spin,
                    child: _Disc(tile: tile),
                  ),
                ),
              ),
            Positioned.fill(
              child: active
                  ? AnimatedBuilder(
                      animation: tilt,
                      builder: (context, child) {
                        final t = tilt.value * math.pi * 2;
                        return Transform(
                          alignment: Alignment.center,
                          transform: Matrix4.identity()
                            ..setEntry(3, 2, 0.0011)
                            ..rotateX(math.sin(t) * 0.045)
                            ..rotateY(math.cos(t) * 0.07),
                          child: child,
                        );
                      },
                      child: card,
                    )
                  : card,
            ),
          ],
        );
      },
    );
  }
}

/// A game's disc: grooves in its colour around a label of its cover.
class _Disc extends StatelessWidget {
  const _Disc({required this.tile});

  final GameTile tile;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = Color(tile.color);
    return LayoutBuilder(
      builder: (context, constraints) {
        final d = constraints.biggest.shortestSide;
        return DecoratedBox(
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            gradient: SweepGradient(
              colors: [
                darken(color, 0.55),
                lighten(color, 0.1),
                darken(color, 0.45),
                lighten(color, 0.25),
                darken(color, 0.55),
              ],
            ),
            boxShadow: [BoxShadow(color: c.shadow, blurRadius: d * 0.06)],
          ),
          child: CustomPaint(
            painter: _GroovePainter(c.onArt.withValues(alpha: 0.10)),
            child: Center(
              child: SizedBox.square(
                dimension: d * 0.42,
                child: ClipOval(
                  child: Stack(
                    fit: StackFit.expand,
                    children: [
                      CoverArt(
                        name: tile.name,
                        color: color,
                        coverPath: tile.coverPath,
                        showTitle: false,
                        showGlyph: false,
                      ),
                      Center(
                        child: Container(
                          width: d * 0.07,
                          height: d * 0.07,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: c.base,
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _GroovePainter extends CustomPainter {
  const _GroovePainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..color = color;
    final r = size.shortestSide / 2;
    final centre = size.center(Offset.zero);
    for (var f = 0.48; f < 0.98; f += 0.06) {
      canvas.drawCircle(centre, r * f, paint);
    }
  }

  @override
  bool shouldRepaint(_GroovePainter old) => old.color != color;
}

/// The focused game's name and state under the strip.
class _CarouselInfo extends StatelessWidget {
  const _CarouselInfo({super.key, required this.tile});

  final GameTile tile;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: RdSpace.xl),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              tile.name,
              textAlign: TextAlign.center,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.headlineMedium?.copyWith(
                fontFamily: context.tokens.fonts.display,
              ),
            ),
            const SizedBox(height: RdSpace.xs),
            Wrap(
              alignment: WrapAlignment.center,
              spacing: RdSpace.sm,
              children: [
                StatChip(tile.platformName, icon: RdIcons.gamepad),
                StatChip(
                  installLabel(context.l10n, tile.install),
                  icon: tile.install is InstallStatus_Installed
                      ? RdIcons.installed
                      : RdIcons.cloud,
                ),
                if (tile.favorite)
                  StatChip(
                    context.l10n.gameFavourite,
                    icon: RdIcons.heart,
                    color: c.favorite,
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
