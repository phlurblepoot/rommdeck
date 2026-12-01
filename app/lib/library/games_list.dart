import 'dart:async';
import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/rd_icon_view.dart';
import 'library_view.dart';
import 'library_widgets.dart';

/// The list layout (05 §5.3, iiSU XMB): a text list beside a details pane
/// with the focused game's summary, play time and save status. Rows have a
/// fixed height, so the list builds only what shows and a jump lands
/// anywhere in a 30,000-game list at once.
class GamesList extends ConsumerStatefulWidget {
  const GamesList({
    super.key,
    required this.query,
    required this.total,
    required this.focused,
    required this.storageId,
    this.autofocus = true,
    this.jumpSlot,
  });

  /// Where the page looks for the layout on screen (L3/R3).
  final JumpSlot? jumpSlot;

  final LibraryQuery query;
  final int total;
  final ValueNotifier<GameTile?> focused;
  final String storageId;
  final bool autofocus;

  /// A row's height, gap included: 76 at 1×, growing with the text scale
  /// (05 §5.10) so the name and its detail line fit.
  static double rowExtent(BuildContext context) =>
      36 + MediaQuery.textScalerOf(context).scale(40);

  /// The details pane shows from this width.
  static const paneFrom = 760.0;

  @override
  ConsumerState<GamesList> createState() => _GamesListState();
}

class _GamesListState extends ConsumerState<GamesList>
    implements LibraryJumpTarget {
  final ScrollController _scroll = ScrollController();
  int _index = 0;

  @override
  void initState() {
    super.initState();
    widget.jumpSlot?.claim(this);
  }

  @override
  void dispose() {
    widget.jumpSlot?.release(this);
    _scroll.dispose();
    super.dispose();
  }

  @override
  (LibraryQuery, int)? get jumpFrom => (widget.query, _index);

  @override
  void jumpTo(int index) {
    // Later jumps start from here even before the row has focus.
    _index = index;
    scrollToOffset(
      context,
      _scroll,
      math.max(
        0,
        index * GamesList.rowExtent(context) - GamesList.rowExtent(context),
      ),
    );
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

  @override
  Widget build(BuildContext context) {
    ref.watch(libraryPagerProvider(widget.query));
    final pager = pagerOf(ref, widget.query);
    final actions = GameActions.of(context);
    final total = widget.total;
    final list = ListView.builder(
      key: PageStorageKey('${widget.storageId}/list'),
      controller: _scroll,
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xl,
        RdSpace.sm,
        RdSpace.xl,
        RdSpace.xl,
      ),
      itemExtent: GamesList.rowExtent(context),
      scrollCacheExtent: const ScrollCacheExtent.viewport(0.5),
      itemCount: total,
      itemBuilder: (context, i) {
        pager.ensureIndex(math.min(total - 1, i + kLibraryPageSize ~/ 2));
        final tile = pager.itemAt(i);
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: RdSpace.xs),
          child: tile == null
              ? const SkeletonTile()
              : _ListRow(
                  key: ValueKey(tile.id),
                  tile: tile,
                  autofocus: i == 0 && widget.autofocus,
                  onOpen: () => actions.openGame(tile),
                  onOptions: () => actions.options(tile),
                  onFocus: () {
                    _index = i;
                    widget.focused.value = tile;
                  },
                ),
        );
      },
    );
    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth < GamesList.paneFrom) return list;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(flex: 11, child: list),
            Expanded(
              flex: 9,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(
                  0,
                  RdSpace.sm,
                  RdSpace.xl,
                  RdSpace.xl,
                ),
                child: DetailsPane(focused: widget.focused),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _ListRow extends StatelessWidget {
  const _ListRow({
    super.key,
    required this.tile,
    required this.onOpen,
    required this.onOptions,
    required this.onFocus,
    this.autofocus = false,
  });

  final GameTile tile;
  final bool autofocus;
  final VoidCallback onOpen;
  final VoidCallback onOptions;
  final VoidCallback onFocus;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final color = Color(tile.color);
    return NavFocusable(
      id: 'game:${tile.id}',
      label: tile.name,
      semanticLabel: a11yList(l, [
        gameSemanticLabel(l, tile),
        if (tile.lastPlayed != null)
          l.libraryPlayedWhen(formatWhen(l, tile.lastPlayed)),
      ]),
      color: color,
      confirmLabel: l.hintOpen,
      onConfirm: onOpen,
      onOptions: onOptions,
      autofocus: autofocus,
      focusScale: 1.02,
      radius: context.radii.md,
      onFocusChange: (f) {
        if (f) onFocus();
      },
      child: Container(
        padding: const EdgeInsets.all(RdSpace.xs + 2),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.6),
          borderRadius: BorderRadius.circular(context.radii.md),
        ),
        child: Row(
          children: [
            AspectRatio(
              aspectRatio: 1,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(context.radii.sm),
                child: CoverArt(
                  name: tile.name,
                  color: color,
                  coverPath: tile.coverPath,
                  showTitle: false,
                ),
              ),
            ),
            const SizedBox(width: RdSpace.md),
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tile.name,
                    style: context.text.titleMedium,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 2),
                  Text(
                    l.libraryPlatformAndState(
                      tile.platformName,
                      installLabel(l, tile.install),
                    ),
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ],
              ),
            ),
            if (tile.sync_ == SyncBadge.conflict ||
                tile.sync_ == SyncBadge.pending) ...[
              RdIconView(
                saveStatusIcon(tile.sync_),
                color: saveStatusColor(c, tile.sync_),
                size: 18,
              ),
              const SizedBox(width: RdSpace.sm),
            ],
            if (tile.favorite)
              RdIconView(RdIcons.heart, color: c.favorite, size: 18),
            SizedBox(
              width: 104,
              child: Text(
                tile.lastPlayed == null
                    ? ''
                    : formatRelative(l, tile.lastPlayed),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                textAlign: TextAlign.right,
                style: context.text.bodySmall?.copyWith(color: c.textMuted),
              ),
            ),
            const SizedBox(width: RdSpace.sm),
          ],
        ),
      ),
    );
  }
}

/// The focused game's summary, play time and save status. It follows focus
/// after a short pause, so scrolling fast does not ask for every game.
class DetailsPane extends ConsumerStatefulWidget {
  const DetailsPane({super.key, required this.focused});

  final ValueNotifier<GameTile?> focused;

  @override
  ConsumerState<DetailsPane> createState() => _DetailsPaneState();
}

class _DetailsPaneState extends ConsumerState<DetailsPane> {
  GameTile? _shown;
  Timer? _settle;

  @override
  void initState() {
    super.initState();
    _shown = widget.focused.value;
    widget.focused.addListener(_onFocus);
  }

  @override
  void didUpdateWidget(DetailsPane oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.focused != widget.focused) {
      oldWidget.focused.removeListener(_onFocus);
      widget.focused.addListener(_onFocus);
    }
  }

  @override
  void dispose() {
    _settle?.cancel();
    widget.focused.removeListener(_onFocus);
    super.dispose();
  }

  void _onFocus() {
    _settle?.cancel();
    _settle = Timer(context.motion.fast, () {
      if (mounted) setState(() => _shown = widget.focused.value);
    });
  }

  @override
  Widget build(BuildContext context) {
    final t = _shown;
    final c = context.rd;
    return Container(
      padding: const EdgeInsets.all(RdSpace.xl),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.55),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: AnimatedSwitcher(
        duration: context.motion.medium,
        child: t == null
            ? const SizedBox.expand()
            : _Details(key: ValueKey(t.id), tile: t),
      ),
    );
  }
}

class _Details extends ConsumerWidget {
  const _Details({super.key, required this.tile});

  final GameTile tile;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final t = tile;
    final summary = ref.watch(gameSummaryProvider(t.id)).value;
    final save = summary?.save ?? t.sync_;
    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AspectRatio(
            aspectRatio: 16 / 9,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(context.radii.md),
              child: CoverArt(
                name: t.name,
                color: Color(t.color),
                coverPath: summary?.heroPath ?? t.coverPath,
                platformSlug: t.platformSlug,
              ),
            ),
          ),
          const SizedBox(height: RdSpace.lg),
          Text(
            t.name,
            style: context.text.headlineSmall?.copyWith(
              fontFamily: context.tokens.fonts.display,
            ),
          ),
          Text(
            [
              t.platformName,
              if (summary?.releaseYear != null) '${summary!.releaseYear}',
              ...?summary?.genres.take(3),
            ].join(' · '),
            style: context.text.bodyMedium?.copyWith(color: c.textMuted),
          ),
          const SizedBox(height: RdSpace.md),
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            children: [
              StatChip(
                playtimeLine(context.l10n, summary?.playtimeMinutes ?? 0),
                icon: RdIcons.timer,
              ),
              StatChip(
                saveStatusLabel(context.l10n, save),
                icon: saveStatusIcon(save),
                color: saveStatusColor(c, save),
              ),
              if (summary?.lastSynced != null)
                StatChip(
                  context.l10n.librarySyncedWhen(
                    formatWhen(context.l10n, summary!.lastSynced),
                  ),
                  icon: RdIcons.clock,
                ),
              StatChip(
                installLabel(context.l10n, t.install),
                icon: t.install is InstallStatus_Installed
                    ? RdIcons.installed
                    : RdIcons.cloud,
              ),
              if (t.favorite)
                StatChip(
                  context.l10n.gameFavourite,
                  icon: RdIcons.heart,
                  color: c.favorite,
                ),
            ],
          ),
          if (summary?.summary != null) ...[
            const SizedBox(height: RdSpace.md),
            Text(
              summary!.summary!,
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
            ),
          ],
        ],
      ),
    );
  }
}
