import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../home/home_tiles.dart' show gamesCount;
import '../l10n/l10n.dart';
import '../library/library_view.dart';
import '../library/platform_layouts.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';

/// The nav group of the page header's buttons.
const _headerGroup = 'header';

/// The Library tab's root (design 05 §5.3): the folders (All games, smart
/// folders, RomM collections) and the platforms, in one of three layouts
/// the user picks from the Select quick menu: a grid of cards, a showcase
/// carousel, or an XMB-style list.
class PlatformsPage extends ConsumerStatefulWidget {
  const PlatformsPage({super.key});

  @override
  ConsumerState<PlatformsPage> createState() => _PlatformsPageState();
}

class _PlatformsPageState extends ConsumerState<PlatformsPage> {
  final ValueNotifier<LibraryEntry?> _focused = ValueNotifier(null);

  @override
  void initState() {
    super.initState();
    ensureLibraryImageCache();
  }

  @override
  void dispose() {
    _focused.dispose();
    super.dispose();
  }

  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final layout = platformsLayoutOf(context, ref);
    final choices = ref.read(pageLayoutChoicesProvider.notifier);
    final l10n = context.l10n;
    return [
      QuickMenuSection(l10n.menuLayout, [
        QuickMenuChoice<PlatformsLayout>(
          id: 'layout',
          label: l10n.menuLayout,
          options: [
            for (final l in PlatformsLayout.values)
              QuickMenuOption(l, l.label(l10n), icon: l.icon),
          ],
          selected: layout,
          onSelected: (l) => choices.choose(kPlatformsPage, l.name),
        ),
      ]),
      QuickMenuSection(l10n.tabLibrary, [
        QuickMenuAction(
          id: 'search',
          label: l10n.menuSearch,
          icon: RdIcons.search,
          onSelected: ref.read(shellProvider.notifier).openSearch,
        ),
        QuickMenuAction(
          id: 'refresh',
          label: l10n.libraryRefresh,
          icon: RdIcons.refresh,
          onSelected: () => ref.read(bridgeProvider).libraryRefresh(),
        ),
      ]),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final platforms = ref.watch(platformsProvider);
    final folders = ref.watch(libraryFoldersProvider);
    final layout = platformsLayoutOf(context, ref);
    final shell = ref.read(shellProvider.notifier);
    final c = context.rd;

    Widget content;
    if (platforms.hasError && !platforms.hasValue) {
      content = PageError(
        error: platforms.error!,
        onRetry: () => ref.invalidate(platformsProvider),
      );
    } else if (!platforms.hasValue) {
      content = const PageLoading();
    } else {
      final list = platforms.value!;
      final games = list.fold<int>(0, (n, p) => n + p.gameCount);
      final installed = list.fold<int>(0, (n, p) => n + p.installedCount);
      final data = PlatformsData(
        // Folders that failed to load leave the platforms usable.
        folders: folders.value == null
            ? const []
            : folderEntries(context.l10n, c, folders.value!),
        platforms: [for (final p in list) platformEntry(p)],
        open: (e) => shell.push(e.route),
        focused: _focused,
      );
      final header = _Header(
        games: games,
        platforms: list.length,
        installed: installed,
        compact: layout != PlatformsLayout.grid,
      );
      content = list.isEmpty && data.folders.isEmpty
          ? Column(
              children: [
                header,
                Expanded(
                  child: Center(
                    child: EmptyState(
                      icon: RdIcons.library,
                      title: context.l10n.libraryEmptyTitle,
                      message: context.l10n.libraryEmptyMessage,
                    ),
                  ),
                ),
              ],
            )
          : switch (layout) {
              PlatformsLayout.grid => PlatformsGrid(data: data, header: header),
              PlatformsLayout.showcase => PlatformsShowcase(
                data: data,
                header: header,
              ),
              PlatformsLayout.xmb => PlatformsXmb(data: data, header: header),
            };
    }

    return NavScope(
      scopeId: const PlatformsRoute().scopeId,
      groups: const {
        _headerGroup: NavGroupRules(),
        foldersGroup: NavGroupRules.row(),
        platformsGroup: NavGroupRules(),
      },
      child: QuickMenuSource(
        title: context.l10n.tabLibrary,
        builder: _menu,
        child: AnimatedSwitcher(
          duration: context.motion.medium,
          child: KeyedSubtree(key: ValueKey(layout), child: content),
        ),
      ),
    );
  }
}

class _Header extends ConsumerWidget {
  const _Header({
    required this.games,
    required this.platforms,
    required this.installed,
    this.compact = false,
  });

  final int games;
  final int platforms;
  final int installed;
  final bool compact;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final shell = ref.read(shellProvider.notifier);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        RdSpace.xl,
        compact ? RdSpace.lg : RdSpace.xl,
        RdSpace.xl,
        compact ? RdSpace.xs : 0,
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  context.l10n.tabLibrary,
                  style: compact
                      ? context.text.headlineSmall
                      : context.text.headlineMedium,
                ),
                const SizedBox(height: 2),
                Text(
                  context.l10n.libraryHeaderCounts(
                    gamesCount(context.l10n, games),
                    platforms,
                    installed,
                  ),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.bodyMedium?.copyWith(
                    color: context.rd.textMuted,
                  ),
                ),
              ],
            ),
          ),
          RdButton(
            id: 'search',
            group: _headerGroup,
            label: context.l10n.menuSearch,
            icon: RdIcons.search,
            onPressed: shell.openSearch,
          ),
          const SizedBox(width: RdSpace.sm),
          RdButton(
            id: 'view',
            group: _headerGroup,
            label: context.l10n.libraryView,
            icon: RdIcons.tune,
            onPressed: () => openQuickMenu(context, ref),
          ),
        ],
      ),
    );
  }
}
