import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/dialogs.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'downloads_state.dart';

/// "Free up space" (design 05 §5.5, 02 §2.5): every installed game, the one
/// untouched longest first (the core's order: last played, or installed if
/// later; then the bigger game). A toggles a game; Uninstall asks once,
/// with the space it frees, then removes them all. Saves stay in the vault
/// and on RomM.
class FreeSpacePage extends ConsumerStatefulWidget {
  const FreeSpacePage({super.key});

  @override
  ConsumerState<FreeSpacePage> createState() => _FreeSpacePageState();
}

class _FreeSpacePageState extends ConsumerState<FreeSpacePage> {
  final Set<int> _selected = {};
  bool _busy = false;

  int _freed(List<InstalledGame> games) => games
      .where((g) => _selected.contains(g.game.id))
      .fold(0, (sum, g) => sum + g.sizeBytes.toInt());

  void _toggle(int id) => setState(() {
    if (!_selected.remove(id)) _selected.add(id);
  });

  Future<void> _uninstall(List<InstalledGame> games) async {
    final chosen = games.where((g) => _selected.contains(g.game.id)).toList();
    if (chosen.isEmpty) return;
    final l = context.l10n;
    final freed = formatBytesInt(l, _freed(games));
    final ok = await confirmDialog(
      context,
      scopeId: 'dialog/free-space',
      title: chosen.length == 1
          ? l.freeSpaceUninstallOne(chosen.single.game.name)
          : l.freeSpaceUninstallMany(chosen.length),
      message: l.freeSpaceUninstallMessage(chosen.length, freed),
      confirmLabel: l.freeSpaceUninstall,
      icon: RdIcons.delete,
      danger: true,
    );
    if (!ok || !mounted) return;
    setState(() => _busy = true);
    final toasts = ref.read(toastProvider.notifier);
    try {
      final report = await ref.read(bridgeProvider).uninstallGames([
        for (final g in chosen) g.game.id,
      ]);
      if (!mounted) return;
      _selected.removeAll(report.removed);
      if (report.removed.isNotEmpty) {
        toasts.showText(
          NoticeLevel.success,
          (l) => l.freeSpaceFreed(formatBytes(l, report.freedBytes)),
        );
      }
      for (final f in report.failed) {
        toasts.showText(
          NoticeLevel.error,
          (l) => l.freeSpaceGameFailed(f.gameName, f.message),
        );
      }
    } catch (e) {
      toasts.showText(
        NoticeLevel.error,
        (l) => l.errorCouldNotUninstall(describeError(e)),
      );
    } finally {
      if (mounted) setState(() => _busy = false);
      ref.invalidate(freeUpProvider);
      ref.invalidate(storageProvider);
      ref.read(libraryEpochProvider.notifier).bump();
      ref.read(homeEpochProvider.notifier).bump();
    }
    // Back to the list, at the game now untouched longest.
    final left = await ref.read(freeUpProvider.future);
    if (mounted && left.isNotEmpty) _focusOnPage('free:${left.first.game.id}');
  }

  /// Focuses [id] once this page's layer is active again (the question's
  /// layer stays active while it fades out).
  void _focusOnPage(String id, [int frames = 90]) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final nav = ref.read(navControllerProvider);
      if (nav.activeLayer?.scopeId == const FreeSpaceRoute().scopeId) {
        nav.focusId(id);
      } else if (frames > 0) {
        _focusOnPage(id, frames - 1);
        WidgetsBinding.instance.scheduleFrame();
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final games = ref.watch(freeUpProvider);
    final storage = ref.watch(storageProvider).value;
    final c = context.rd;
    final l = context.l10n;
    return NavScope(
      scopeId: const FreeSpaceRoute().scopeId,
      child: games.when(
        skipLoadingOnRefresh: true,
        loading: () => const PageLoading(),
        error: (e, _) =>
            PageError(error: e, onRetry: () => ref.invalidate(freeUpProvider)),
        data: (list) {
          final present = {for (final g in list) g.game.id};
          _selected.retainAll(present);
          final freed = _freed(list);
          // The header scrolls with the list, so a short screen or large
          // text (05 §5.10) leaves room for the games.
          final header = Padding(
            padding: const EdgeInsets.fromLTRB(
              RdSpace.xl,
              RdSpace.xl,
              RdSpace.xl,
              RdSpace.md,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l.freeSpaceTitle, style: context.text.headlineMedium),
                const SizedBox(height: RdSpace.xs),
                Text(
                  l.freeSpaceIntro,
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
                if (storage != null && storage.roots.isNotEmpty) ...[
                  const SizedBox(height: RdSpace.md),
                  Wrap(
                    spacing: RdSpace.sm,
                    runSpacing: RdSpace.sm,
                    children: [
                      for (final r in storage.roots)
                        InfoChip(
                          l.freeSpaceRootFree(
                            storageRootName(l, r),
                            formatBytes(l, r.root.freeBytes),
                          ),
                          icon: r.volume == StorageVolume.sdCard
                              ? RdIcons.sdCard
                              : RdIcons.devices,
                        ),
                    ],
                  ),
                ],
              ],
            ),
          );
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(
                child: ListView.builder(
                  key: const PageStorageKey('free-space/scroll'),
                  padding: const EdgeInsets.only(bottom: RdSpace.xl),
                  itemCount: list.isEmpty ? 2 : list.length + 1,
                  itemBuilder: (context, i) {
                    if (i == 0) return header;
                    if (list.isEmpty) {
                      return EmptyState(
                        icon: RdIcons.installed,
                        title: l.freeSpaceEmptyTitle,
                        message: l.freeSpaceEmptyMessage,
                      );
                    }
                    final g = list[i - 1];
                    return Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: RdSpace.xl,
                      ),
                      child: _CandidateRow(
                        game: g,
                        selected: _selected.contains(g.game.id),
                        onToggle: _busy ? null : () => _toggle(g.game.id),
                        roots: storage?.roots ?? const [],
                      ),
                    );
                  },
                ),
              ),
              _SelectionBar(
                count: _selected.length,
                freed: freed,
                busy: _busy,
                onClear: _selected.isEmpty
                    ? null
                    : () => setState(_selected.clear),
                onUninstall: _selected.isEmpty || _busy
                    ? null
                    : () => _uninstall(list),
              ),
            ],
          );
        },
      ),
    );
  }
}

class _CandidateRow extends StatelessWidget {
  const _CandidateRow({
    required this.game,
    required this.selected,
    required this.onToggle,
    required this.roots,
  });

  final InstalledGame game;
  final bool selected;
  final VoidCallback? onToggle;
  final List<StorageRoot> roots;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final tile = game.game;
    final root = roots.where((r) => r.root.id == game.rootId).firstOrNull;
    final where = root == null ? null : storageRootName(l, root);
    final touched = game.lastPlayed != null
        ? l.freeSpaceLastPlayed(formatWhen(l, game.lastPlayed))
        : game.installedAt != null
        ? l.freeSpaceNeverPlayedInstalled(formatWhen(l, game.installedAt))
        : l.smartNeverPlayed;
    final size = formatBytes(l, game.sizeBytes);
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.sm),
      child: NavFocusable(
        id: 'free:${tile.id}',
        label: tile.name,
        semanticLabel: a11yList(l, [
          tile.name,
          tile.platformName,
          touched,
          where,
          size,
        ]),
        // A row that is picked or not: a checkbox to screen readers.
        toggled: selected,
        color: Color(tile.color),
        confirmLabel: selected ? l.freeSpaceKeep : l.hintSelect,
        confirmSound: UiSound.toggle,
        onConfirm: onToggle,
        focusScale: 1.015,
        radius: context.radii.lg,
        child: AnimatedContainer(
          duration: context.motion.fast,
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.md,
            vertical: RdSpace.sm,
          ),
          decoration: BoxDecoration(
            color: selected
                ? c.accentColor.withValues(alpha: 0.14)
                : c.glassFillStrong.withValues(alpha: 0.5),
            borderRadius: BorderRadius.circular(context.radii.lg),
            border: Border.all(
              color: selected ? c.accentColor : Colors.transparent,
              width: 1.5,
            ),
          ),
          child: Row(
            children: [
              AnimatedContainer(
                duration: context.motion.fast,
                width: 28,
                height: 28,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  gradient: selected ? c.accent : null,
                  border: selected
                      ? null
                      : Border.all(color: c.textFaint, width: 2),
                ),
                child: selected
                    ? RdIconView(RdIcons.check, size: 18, color: c.onAccent)
                    : null,
              ),
              const SizedBox(width: RdSpace.md),
              SizedBox(
                width: 48,
                height: 48,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(context.radii.md),
                  child: CoverArt(
                    name: tile.name,
                    color: Color(tile.color),
                    coverPath: tile.coverPath,
                    showTitle: false,
                  ),
                ),
              ),
              const SizedBox(width: RdSpace.md),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      tile.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.titleMedium,
                    ),
                    Text(
                      [tile.platformName, touched, ?where].join(' · '),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.bodySmall?.copyWith(
                        color: c.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: RdSpace.lg),
              Text(
                size,
                style: context.text.titleSmall?.copyWith(
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// What is selected and what uninstalling it frees.
class _SelectionBar extends StatelessWidget {
  const _SelectionBar({
    required this.count,
    required this.freed,
    required this.busy,
    required this.onClear,
    required this.onUninstall,
  });

  final int count;
  final int freed;
  final bool busy;
  final VoidCallback? onClear;
  final VoidCallback? onUninstall;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: RdSpace.xl,
        vertical: RdSpace.md,
      ),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.7),
        border: Border(top: BorderSide(color: c.divider)),
      ),
      // The buttons wrap under the summary when they do not fit beside it
      // (narrow screens, large text).
      child: Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: RdSpace.lg,
        runSpacing: RdSpace.sm,
        children: [
          Text(
            count == 0
                ? l.freeSpaceSelectHint
                : l.freeSpaceSelected(count, formatBytesInt(l, freed)),
            style: context.text.titleSmall?.copyWith(
              color: count == 0 ? c.textMuted : c.text,
            ),
          ),
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            children: [
              RdButton(
                id: 'free:clear',
                group: 'free:bar',
                label: l.freeSpaceSelectNone,
                kind: RdButtonKind.ghost,
                onPressed: onClear,
              ),
              RdButton(
                id: 'free:uninstall',
                group: 'free:bar',
                label: busy ? l.freeSpaceUninstalling : l.freeSpaceUninstall,
                icon: RdIcons.delete,
                kind: RdButtonKind.danger,
                onPressed: onUninstall,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
