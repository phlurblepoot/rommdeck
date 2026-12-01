import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/section.dart';
import 'games_page.dart';
import '../widgets/rd_icon_view.dart';

enum GameTab { info, saves }

/// The game page (design 05 §5.4): a hero header, the primary action, a
/// favourite toggle, and Info / Saves tabs.
class GamePage extends ConsumerStatefulWidget {
  const GamePage({super.key, required this.route});

  final GameRoute route;

  @override
  ConsumerState<GamePage> createState() => _GamePageState();
}

class _GamePageState extends ConsumerState<GamePage> {
  GameTab _tab = GameTab.info;

  @override
  Widget build(BuildContext context) {
    final detail = ref.watch(gameDetailProvider(widget.route.gameId));
    return NavScope(
      scopeId: widget.route.scopeId,
      groups: const {'actions': NavGroupRules(), 'tabs': NavGroupRules.row()},
      child: detail.when(
        skipLoadingOnRefresh: true,
        loading: () => const PageLoading(),
        error: (e, _) => PageError(
          error: e,
          onRetry: () =>
              ref.invalidate(gameDetailProvider(widget.route.gameId)),
        ),
        data: (d) => CustomScrollView(
          key: PageStorageKey('${widget.route.scopeId}/scroll'),
          slivers: [
            SliverToBoxAdapter(child: _Hero(detail: d)),
            SliverPadding(
              padding: const EdgeInsets.fromLTRB(
                RdSpace.xl,
                RdSpace.lg,
                RdSpace.xl,
                0,
              ),
              sliver: SliverToBoxAdapter(
                child: _Tabs(
                  tab: _tab,
                  saveCount: d.saves.length,
                  onChanged: (t) => setState(() => _tab = t),
                ),
              ),
            ),
            SliverPadding(
              padding: const EdgeInsets.all(RdSpace.xl),
              sliver: SliverToBoxAdapter(
                child: AnimatedSwitcher(
                  duration: context.motion.medium,
                  child: KeyedSubtree(
                    key: ValueKey(_tab),
                    child: switch (_tab) {
                      GameTab.info => _InfoTab(detail: d),
                      GameTab.saves => _SavesTab(detail: d),
                    },
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Hero extends ConsumerWidget {
  const _Hero({required this.detail});

  final GameDetail detail;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tile = detail.tile;
    final color = Color(tile.color);
    final actions = GameActions.of(context);
    final live = ref.watch(downloadProgressProvider);
    final progress = progressFor(live, tile);
    final primary = primaryActionFor(tile.install);

    final Widget primaryButton = switch (primary) {
      PrimaryAction.play => RdButton(
        id: 'play',
        group: 'actions',
        label: 'Play',
        icon: RdIcons.play,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.play(tile),
      ),
      PrimaryAction.downloadAndPlay => RdButton(
        id: 'play',
        group: 'actions',
        label: 'Download and play',
        icon: RdIcons.cloudDownload,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.download(tile, playWhenReady: true),
      ),
      PrimaryAction.downloading => RdButton(
        id: 'play',
        group: 'actions',
        label: 'Downloading ${((progress ?? 0) * 100).round()}%',
        icon: RdIcons.pause,
        kind: RdButtonKind.secondary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.pause(tile.id),
        trailing: SizedBox(
          width: 22,
          height: 22,
          child: ProgressRing(value: progress ?? 0, stroke: 3),
        ),
      ),
      PrimaryAction.resume => RdButton(
        id: 'play',
        group: 'actions',
        label: 'Resume download',
        icon: RdIcons.play,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.resume(tile.id),
      ),
    };

    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth >= 720;
        final coverW = wide ? 220.0 : 140.0;
        final cover = SizedBox(
          width: coverW,
          height: coverW * 4 / 3,
          child: DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(context.radii.lg),
              boxShadow: [
                BoxShadow(
                  color: darken(color, 0.4).withValues(alpha: 0.45),
                  blurRadius: 30,
                  offset: const Offset(0, 14),
                ),
              ],
            ),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(context.radii.lg),
              child: CoverArt(
                name: tile.name,
                color: color,
                coverPath: tile.coverPath,
                platformSlug: tile.platformSlug,
              ),
            ),
          ),
        );
        final info = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              tile.platformName.toUpperCase(),
              style: context.text.labelLarge?.copyWith(
                color: context.rd.onArt.withValues(alpha: 0.85),
                letterSpacing: 1.5,
              ),
            ),
            const SizedBox(height: RdSpace.xs),
            Text(
              tile.name,
              style: context.text.displaySmall?.copyWith(
                color: context.rd.onArt,
                height: 1.05,
              ),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
            ),
            const SizedBox(height: RdSpace.md),
            Wrap(
              spacing: RdSpace.sm,
              runSpacing: RdSpace.sm,
              children: [
                if (detail.releaseYear != null)
                  _HeroChip(
                    icon: RdIcons.calendar,
                    label: '${detail.releaseYear}',
                  ),
                _HeroChip(
                  icon: RdIcons.timer,
                  label: formatPlaytime(detail.playtimeMinutes),
                ),
                _HeroChip(
                  icon: RdIcons.sdCard,
                  label: formatBytes(detail.sizeBytes),
                ),
                if (detail.player != null)
                  _HeroChip(icon: RdIcons.gamepad, label: detail.player!.name),
                if (tile.sync_ != SyncBadge.none)
                  _HeroChip(
                    icon: RdIcons.save,
                    label: saveStatusLabel(tile.sync_),
                  ),
              ],
            ),
            const SizedBox(height: RdSpace.xl),
            Wrap(
              spacing: RdSpace.md,
              runSpacing: RdSpace.md,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                primaryButton,
                RdIconButton(
                  id: 'favorite',
                  group: 'actions',
                  icon: tile.favorite ? RdIcons.heart : RdIcons.heartOutline,
                  label: tile.favorite
                      ? 'Remove from favourites'
                      : 'Add to favourites',
                  active: tile.favorite,
                  activeColor: context.rd.favorite,
                  size: 56,
                  onPressed: () => actions.setFavorite(tile, !tile.favorite),
                ),
                RdIconButton(
                  id: 'options',
                  group: 'actions',
                  icon: RdIcons.options,
                  label: 'More options',
                  size: 56,
                  onPressed: () => actions.options(tile, onGamePage: true),
                ),
              ],
            ),
          ],
        );
        return Container(
          padding: const EdgeInsets.all(RdSpace.xl),
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                lighten(color, 0.05).withValues(alpha: 0.95),
                darken(color, 0.35).withValues(alpha: 0.9),
              ],
            ),
          ),
          child: wide
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: [
                    cover,
                    const SizedBox(width: RdSpace.xxl),
                    Expanded(child: info),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    cover,
                    const SizedBox(height: RdSpace.lg),
                    info,
                  ],
                ),
        );
      },
    );
  }
}

class _HeroChip extends StatelessWidget {
  const _HeroChip({required this.icon, required this.label});

  final IconData icon;
  final String label;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
      decoration: BoxDecoration(
        color: context.rd.onArt.withValues(alpha: 0.18),
        borderRadius: BorderRadius.circular(context.radii.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          RdIconView(icon, size: 16, color: context.rd.onArt),
          const SizedBox(width: 6),
          Text(
            label,
            style: context.text.labelLarge?.copyWith(color: context.rd.onArt),
          ),
        ],
      ),
    );
  }
}

/// Cocoon-style tabs: the active one grows into a coloured chip.
class _Tabs extends StatelessWidget {
  const _Tabs({
    required this.tab,
    required this.saveCount,
    required this.onChanged,
  });

  final GameTab tab;
  final int saveCount;
  final ValueChanged<GameTab> onChanged;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    Widget item(GameTab t, String label, IconData icon) {
      final active = t == tab;
      return NavFocusable(
        id: 'tab:${t.name}',
        group: 'tabs',
        label: label,
        confirmLabel: 'Show',
        onConfirm: () => onChanged(t),
        focusScale: 1.06,
        radius: 22,
        child: AnimatedContainer(
          duration: context.motion.medium,
          curve: Curves.easeOutBack,
          height: 44,
          padding: EdgeInsets.symmetric(
            horizontal: active ? RdSpace.xl : RdSpace.lg,
          ),
          decoration: BoxDecoration(
            gradient: active ? context.rd.accent : null,
            color: active ? null : c.chip,
            borderRadius: BorderRadius.circular(pillRadius(context, 44)),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              RdIconView(
                icon,
                size: 19,
                color: active ? c.onAccent : c.textMuted,
              ),
              const SizedBox(width: RdSpace.sm),
              Text(
                label,
                style: context.text.titleMedium?.copyWith(
                  color: active ? c.onAccent : c.textMuted,
                ),
              ),
            ],
          ),
        ),
      );
    }

    return Row(
      children: [
        item(GameTab.info, 'Info', RdIcons.info),
        const SizedBox(width: RdSpace.sm),
        item(
          GameTab.saves,
          saveCount == 0 ? 'Saves' : 'Saves · $saveCount',
          RdIcons.save,
        ),
      ],
    );
  }
}

class _InfoTab extends StatelessWidget {
  const _InfoTab({required this.detail});

  final GameDetail detail;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final facts = <(String, String)>[
      if (detail.genres.isNotEmpty) ('Genres', detail.genres.join(', ')),
      if (detail.companies.isNotEmpty)
        ('Companies', detail.companies.join(', ')),
      if (detail.regions.isNotEmpty) ('Regions', detail.regions.join(', ')),
      if (detail.releaseYear != null) ('Released', '${detail.releaseYear}'),
      (
        'Size',
        '${formatBytes(detail.sizeBytes)} in ${detail.fileCount} ${detail.fileCount == 1 ? 'file' : 'files'}',
      ),
      (
        'Play time',
        detail.playtimeMinutes > 0
            ? '${formatPlaytime(detail.playtimeMinutes)} on all devices'
            : 'Not played yet',
      ),
      if (detail.player != null)
        (
          'Player',
          '${detail.player!.name}${detail.player!.installed ? '' : ' (not installed)'}',
        ),
      if (detail.tile.lastPlayed != null)
        ('Last played', formatDateTime(detail.tile.lastPlayed)),
    ];
    final summary = NavFocusable(
      id: 'summary',
      label: 'About ${detail.tile.name}',
      focusScale: 1.01,
      radius: context.radii.lg,
      child: Container(
        width: double.infinity,
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('About', style: context.text.titleMedium),
            const SizedBox(height: RdSpace.sm),
            Text(
              detail.summary ?? 'No description on RomM yet.',
              style: context.text.bodyLarge?.copyWith(
                color: c.textMuted,
                height: 1.5,
              ),
            ),
          ],
        ),
      ),
    );
    final table = NavFocusable(
      id: 'details',
      label: 'Details',
      focusScale: 1.01,
      radius: context.radii.lg,
      child: Container(
        width: double.infinity,
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Details', style: context.text.titleMedium),
            const SizedBox(height: RdSpace.sm),
            for (final (k, v) in facts)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 5),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      width: 110,
                      child: Text(
                        k,
                        style: context.text.bodyMedium?.copyWith(
                          color: c.textMuted,
                        ),
                      ),
                    ),
                    Expanded(
                      child: Text(
                        v,
                        style: context.text.bodyMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
    return LayoutBuilder(
      builder: (context, constraints) => constraints.maxWidth >= 860
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(flex: 3, child: summary),
                const SizedBox(width: RdSpace.lg),
                Expanded(flex: 2, child: table),
              ],
            )
          : Column(
              children: [
                summary,
                const SizedBox(height: RdSpace.lg),
                table,
              ],
            ),
    );
  }
}

class _SavesTab extends ConsumerWidget {
  const _SavesTab({required this.detail});

  final GameDetail detail;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final conflicts =
        (ref.watch(pendingConflictsProvider).value ?? const <ConflictInfo>[])
            .where((x) => x.gameId == detail.tile.id)
            .toList();
    if (detail.saves.isEmpty && conflicts.isEmpty) {
      return const EmptyState(
        icon: RdIcons.save,
        title: 'No saves yet',
        message: 'Saves appear here after you play, and sync with RomM automatically.',
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final conflict in conflicts)
          Padding(
            padding: const EdgeInsets.only(bottom: RdSpace.lg),
            child: Container(
              padding: const EdgeInsets.all(RdSpace.lg),
              decoration: BoxDecoration(
                color: c.danger.withValues(alpha: 0.12),
                borderRadius: BorderRadius.circular(context.radii.lg),
              ),
              child: Row(
                children: [
                  RdIconView(RdIcons.syncProblem, color: c.danger),
                  const SizedBox(width: RdSpace.md),
                  Expanded(
                    child: Text(
                      'The ${conflict.slot} save changed here and on ${conflict.server.device ?? 'another device'}.',
                      style: context.text.bodyLarge,
                    ),
                  ),
                  RdButton(
                    id: 'resolve:${conflict.id}',
                    label: 'Resolve',
                    kind: RdButtonKind.primary,
                    onPressed: () => GameActions.of(context).resolve(conflict),
                  ),
                ],
              ),
            ),
          ),
        for (final line in detail.saves) _SaveLine(line: line),
      ],
    );
  }
}

class _SaveLine extends StatelessWidget {
  const _SaveLine({required this.line});

  final SaveLineInfo line;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Container(
      margin: const EdgeInsets.only(bottom: RdSpace.lg),
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const RdIconView(RdIcons.save, size: 22),
              const SizedBox(width: RdSpace.sm),
              Text(line.slot, style: context.text.titleLarge),
              const SizedBox(width: RdSpace.sm),
              InfoChip(line.emulator, icon: RdIcons.cpu),
              const Spacer(),
              InfoChip(
                saveStatusLabel(line.status),
                color: saveStatusColor(c, line.status),
              ),
            ],
          ),
          const SizedBox(height: RdSpace.xs),
          Text(
            'Last synced ${formatDateTime(line.lastSynced)}',
            style: context.text.bodySmall,
          ),
          const SizedBox(height: RdSpace.md),
          Text(
            'Versions',
            style: context.text.titleSmall?.copyWith(color: c.textMuted),
          ),
          const SizedBox(height: RdSpace.sm),
          for (final v in line.versions)
            Padding(
              padding: const EdgeInsets.only(bottom: RdSpace.sm),
              child: NavFocusable(
                id: 'version:${v.id}',
                label: 'Save from ${formatDateTime(v.createdAt)}',
                focusScale: 1.02,
                radius: context.radii.md,
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: RdSpace.lg,
                    vertical: RdSpace.md,
                  ),
                  decoration: BoxDecoration(
                    color: c.chip,
                    borderRadius: BorderRadius.circular(context.radii.md),
                  ),
                  child: Row(
                    children: [
                      RdIconView(
                        v.isHead ? RdIcons.radioOn : RdIcons.history,
                        size: 20,
                        color: v.isHead ? context.rd.accentColor : c.textMuted,
                      ),
                      const SizedBox(width: RdSpace.md),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              formatDateTime(v.createdAt),
                              style: context.text.titleSmall,
                            ),
                            Text(
                              '${v.device ?? 'Unknown device'} · ${_source(v.source)} · ${formatBytes(v.size)}',
                              style: context.text.bodySmall,
                            ),
                          ],
                        ),
                      ),
                      if (v.isHead)
                        InfoChip('Current', color: context.rd.accentColor),
                      if (v.pinned) ...[
                        const SizedBox(width: 6),
                        const InfoChip('Pinned', icon: RdIcons.pin),
                      ],
                      if (v.onServer) ...[
                        const SizedBox(width: 6),
                        const InfoChip('On RomM', icon: RdIcons.synced),
                      ],
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }

  static String _source(String s) => switch (s) {
    'session' => 'Played here',
    'download' => 'From RomM',
    'adopted' => 'Found on disk',
    'restore' => 'Restored',
    'import' => 'Imported',
    _ => s,
  };
}
