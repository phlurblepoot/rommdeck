import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../library/games_carousel.dart';
import '../library/games_grid.dart';
import '../library/games_list.dart';
import '../library/games_rows.dart';
import '../library/library_view.dart';
import '../library/library_widgets.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';

export '../library/library_view.dart'
    show GamesLayout, GamesView, gamesViewProvider, queryFor, sortLabel;
export '../library/library_widgets.dart' show saveStatusLabel, saveStatusColor;

/// The nav group of the page header (title, Sort & view, search).
const _headerGroup = 'header';

/// The nav group of the carousel's platform pills.
const _pillsGroup = 'pills';

/// A games page (design 05 §5.3): a platform, a collection, a smart folder
/// or search results, in one of four layouts remembered per page: grid,
/// carousel, rows or list. Sort, filter and layout open from the Select
/// quick menu (or the header's Sort & view button); L3/R3 jump by letter;
/// the focused game's art crossfades behind.
class GamesPage extends ConsumerStatefulWidget {
  const GamesPage({super.key, required this.route});

  final GamesRoute route;

  @override
  ConsumerState<GamesPage> createState() => _GamesPageState();
}

class _GamesPageState extends ConsumerState<GamesPage> {
  late final TextEditingController _search;
  final ValueNotifier<GameTile?> _focused = ValueNotifier(null);
  final ValueNotifier<String?> _jumpLabel = ValueNotifier(null);
  final JumpSlot _jumps = JumpSlot();

  /// Jump indexes asked for on this page, until the library changes.
  final Map<LibraryQuery, Future<LibraryJumpIndex>> _indexes = {};
  Timer? _debounce;
  Timer? _jumpHide;

  GamesRoute get route => widget.route;

  @override
  void initState() {
    super.initState();
    ensureLibraryImageCache();
    _search = TextEditingController(
      text: ref.read(gamesViewProvider(widget.route)).search,
    );
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _jumpHide?.cancel();
    _search.dispose();
    _focused.dispose();
    _jumpLabel.dispose();
    super.dispose();
  }

  void _onSearch(String text) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 220), () {
      if (mounted) {
        ref
            .read(gamesViewProvider(route).notifier)
            .update((v) => v.copyWith(search: text));
      }
    });
  }

  /// The carousel shows platform pills on a platform's page.
  bool _pills(GamesLayout layout) =>
      layout == GamesLayout.carousel &&
      route.platformId != null &&
      route.collectionId == null &&
      !route.search;

  bool _onCommand(NavCommand command) {
    switch (command) {
      case NavCommand.letterPrev:
        unawaited(_jump(forward: false));
        return true;
      case NavCommand.letterNext:
        unawaited(_jump(forward: true));
        return true;
      case NavCommand.tabPrev || NavCommand.tabNext:
        final layout = gamesLayoutOf(context, ref, gamesPageId(route));
        if (!_pills(layout)) return false;
        _switchPlatform(command == NavCommand.tabNext ? 1 : -1);
        return true;
      default:
        return false;
    }
  }

  /// L3/R3: to the previous or next letter (year, month) of the focused
  /// list, with the letter shown large for a moment.
  Future<void> _jump({required bool forward}) async {
    final target = _jumps.target;
    final from = target?.jumpFrom;
    if (target == null || from == null) return;
    final (query, position) = from;
    final bridge = ref.read(bridgeProvider);
    final LibraryJumpIndex index;
    try {
      index = await _indexes.putIfAbsent(
        query,
        () => bridge.libraryJumpIndex(query),
      );
    } catch (_) {
      _indexes.remove(query);
      return;
    }
    if (!mounted || !identical(_jumps.target, target)) return;
    final jump = bridge.libraryJumpFrom(index, position, forward: forward);
    if (jump == null) return;
    target.jumpTo(jump.offset);
    _jumpLabel.value = jumpKeyLabel(index.kind, jump.key);
    _jumpHide?.cancel();
    _jumpHide = Timer(const Duration(milliseconds: 900), () {
      if (mounted) _jumpLabel.value = null;
    });
  }

  /// LB/RB in the carousel: the previous or next platform, in this page's
  /// place.
  void _switchPlatform(int delta) {
    final platforms = ref.read(platformsProvider).value;
    if (platforms == null || platforms.isEmpty) return;
    final i = platforms.indexWhere((p) => p.id == route.platformId);
    final n = platforms.length;
    final next = platforms[((i < 0 ? 0 : i) + delta + n) % n];
    _openPlatform(next, forward: delta > 0);
  }

  void _openPlatform(PlatformTile p, {required bool forward}) {
    if (p.id == route.platformId) return;
    ref
        .read(shellProvider.notifier)
        .replace(
          GamesRoute(title: p.name, platformId: p.id, color: Color(p.color)),
          forward: forward,
        );
  }

  // ---------- The quick menu ----------

  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final view = ref.watch(gamesViewProvider(route));
    final viewer = ref.read(gamesViewProvider(route).notifier);
    final page = gamesPageId(route);
    final layout = gamesLayoutOf(context, ref, page);
    final choices = ref.read(pageLayoutChoicesProvider.notifier);
    final zoom = gridZoomOf(context, ref);
    return [
      QuickMenuSection('Sort', [
        QuickMenuChoice<LibrarySort>(
          id: 'sort',
          label: 'Sort by',
          options: [
            for (final s in LibrarySort.values)
              QuickMenuOption(s, sortLabel(s), icon: sortIcon(s)),
          ],
          selected: view.sort,
          onSelected: viewer.sortBy,
        ),
        QuickMenuChoice<bool>(
          id: 'order',
          label: 'Order',
          options: [
            for (final r in [false, true])
              QuickMenuOption(r, directionLabel(view.sort, reverse: r)),
          ],
          selected: view.reverse,
          onSelected: (r) => viewer.update((v) => v.copyWith(reverse: r)),
        ),
      ]),
      QuickMenuSection('Filter', [
        if (!route.installedOnly)
          QuickMenuToggle(
            id: 'filter:installed',
            label: 'Installed only',
            icon: RdIcons.installed,
            value: view.installedOnly,
            onChanged: (on) =>
                viewer.update((v) => v.copyWith(installedOnly: on)),
          ),
        if (!route.favoritesOnly)
          QuickMenuToggle(
            id: 'filter:favorites',
            label: 'Favourites only',
            icon: RdIcons.heart,
            value: view.favoritesOnly,
            onChanged: (on) =>
                viewer.update((v) => v.copyWith(favoritesOnly: on)),
          ),
        if (route.played == null)
          QuickMenuChoice<bool?>(
            id: 'filter:played',
            label: 'Played',
            options: const [
              QuickMenuOption(null, 'All'),
              QuickMenuOption(true, 'Played'),
              QuickMenuOption(false, 'Never played'),
            ],
            selected: view.played,
            onSelected: (p) =>
                viewer.update((v) => v.copyWith(played: () => p)),
          ),
      ]),
      QuickMenuSection('Layout', [
        QuickMenuChoice<GamesLayout>(
          id: 'layout',
          label: 'Layout',
          options: [
            for (final l in GamesLayout.values)
              QuickMenuOption(l, l.label, icon: l.icon),
          ],
          selected: layout,
          onSelected: (l) => choices.choose(page, l.name),
        ),
        if (layout == GamesLayout.grid) ...[
          QuickMenuAction(
            id: 'zoom-in',
            label: 'Larger covers',
            icon: RdIcons.grid,
            keepOpen: true,
            enabled: zoom < kGridZoomMax,
            onSelected: () => choices.choose(kGridZoomPage, 'zoom-${zoom + 1}'),
          ),
          QuickMenuAction(
            id: 'zoom-out',
            label: 'Smaller covers',
            icon: RdIcons.apps,
            keepOpen: true,
            enabled: zoom > kGridZoomMin,
            onSelected: () => choices.choose(kGridZoomPage, 'zoom-${zoom - 1}'),
          ),
        ],
        if (layout == GamesLayout.carousel)
          QuickMenuToggle(
            id: 'disc',
            label: 'Spin the disc',
            icon: RdIcons.radioOn,
            value: discSpinOf(context, ref),
            onChanged: (on) =>
                choices.choose(kCarouselDiscPage, on ? 'disc-on' : 'disc-off'),
          ),
      ]),
    ];
  }

  // ---------- Building ----------

  @override
  Widget build(BuildContext context) {
    ref.listen(libraryEpochProvider, (_, _) => _indexes.clear());
    final view = ref.watch(gamesViewProvider(route));
    final query = queryFor(route, view);
    final pager = ref.watch(libraryPagerProvider(query));
    final total = pager.total;
    final page = gamesPageId(route);
    final layout = gamesLayoutOf(context, ref, page);
    final pills = _pills(layout);
    final rows = layout == GamesLayout.rows
        ? ref.watch(libraryRowsProvider(query)).value
        : null;
    // A new list starts at the top (its own scroll offsets).
    final storageId = '${route.scopeId}/${query.hashCode}';

    Widget body;
    if (pager.error != null && pager.items.isEmpty) {
      body = PageError(
        error: pager.error!,
        onRetry: () => ref.invalidate(libraryPagerProvider(query)),
      );
    } else if (total == null) {
      body = const PageLoading();
    } else if (total == 0) {
      body = Center(
        child: EmptyState(
          icon: view.search.isNotEmpty ? RdIcons.searchOff : RdIcons.library,
          title: view.search.isNotEmpty
              ? 'No games match "${view.search}"'
              : 'No games here',
          message: view.filtered && !route.search
              ? 'Try turning off a filter in Sort & view.'
              : null,
        ),
      );
    } else {
      final autofocus = !route.search;
      body = switch (layout) {
        GamesLayout.grid => GamesGrid(
          query: query,
          total: total,
          zoom: gridZoomOf(context, ref),
          focused: _focused,
          storageId: storageId,
          autofocus: autofocus,
          jumpSlot: _jumps,
        ),
        GamesLayout.carousel => GamesCarousel(
          query: query,
          total: total,
          focused: _focused,
          storageId: storageId,
          discSpin: discSpinOf(context, ref),
          autofocus: autofocus,
          jumpSlot: _jumps,
        ),
        GamesLayout.rows => GamesRows(
          query: query,
          focused: _focused,
          storageId: storageId,
          autofocus: autofocus,
          jumpSlot: _jumps,
        ),
        GamesLayout.list => GamesList(
          query: query,
          total: total,
          focused: _focused,
          storageId: storageId,
          autofocus: autofocus,
          jumpSlot: _jumps,
        ),
      };
    }

    return NavScope(
      scopeId: route.scopeId,
      groups: {
        _headerGroup: const NavGroupRules(),
        _pillsGroup: const NavGroupRules.row(),
        carouselGroup: const NavGroupRules.row(),
        ...?(rows == null ? null : GamesRows.groupsFor(rows)),
      },
      onCommand: _onCommand,
      child: QuickMenuSource(
        title: route.title,
        builder: _menu,
        child: Stack(
          fit: StackFit.expand,
          children: [
            LibraryBackdrop(
              focused: _focused,
              strength: switch (layout) {
                GamesLayout.rows || GamesLayout.carousel => 0.45,
                _ => 0.22,
              },
            ),
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _Header(
                  route: route,
                  view: view,
                  total: total,
                  search: route.search ? _search : null,
                  onSearch: _onSearch,
                  onSubmitSearch: (text) {
                    _debounce?.cancel();
                    ref
                        .read(gamesViewProvider(route).notifier)
                        .update((v) => v.copyWith(search: text));
                  },
                ),
                if (pills)
                  _PlatformPills(
                    current: route.platformId,
                    onOpen: (p, forward) => _openPlatform(p, forward: forward),
                  ),
                Expanded(
                  child: AnimatedSwitcher(
                    duration: context.motion.medium,
                    child: KeyedSubtree(
                      key: ValueKey((layout, query)),
                      child: body,
                    ),
                  ),
                ),
              ],
            ),
            JumpIndicator(label: _jumpLabel),
          ],
        ),
      ),
    );
  }
}

class _Header extends ConsumerWidget {
  const _Header({
    required this.route,
    required this.view,
    required this.total,
    required this.search,
    required this.onSearch,
    required this.onSubmitSearch,
  });

  final GamesRoute route;
  final GamesView view;
  final int? total;

  /// The search field's text, on the search page.
  final TextEditingController? search;
  final ValueChanged<String> onSearch;
  final ValueChanged<String> onSubmitSearch;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final n = total;
    final summary = [
      n == null ? 'Loading…' : (n == 1 ? '1 game' : '$n games'),
      '${sortLabel(view.sort)}, ${directionLabel(view.sort, reverse: view.reverse)}',
      if (view.installedOnly && !route.installedOnly) 'installed only',
      if (view.favoritesOnly && !route.favoritesOnly) 'favourites only',
      if (view.played != null && route.played == null)
        view.played! ? 'played' : 'never played',
    ].join(' · ');
    final field = search;
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xl,
        RdSpace.lg,
        RdSpace.xl,
        RdSpace.sm,
      ),
      child: Row(
        children: [
          if (route.color != null) ...[
            Container(
              width: 14,
              height: 14,
              decoration: BoxDecoration(
                color: route.color,
                shape: BoxShape.circle,
              ),
            ),
            const SizedBox(width: RdSpace.sm + 2),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  route.title,
                  style: context.text.headlineMedium,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                Text(
                  summary,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
              ],
            ),
          ),
          if (field != null) ...[
            const SizedBox(width: RdSpace.lg),
            SizedBox(
              width: 320,
              child: NavTextField(
                id: 'search-field',
                group: _headerGroup,
                controller: field,
                hint: 'Search your library',
                label: 'Search',
                icon: RdIcons.search,
                autofocus: true,
                editOnStart: true,
                onChanged: onSearch,
                onSubmitted: onSubmitSearch,
              ),
            ),
          ],
          const SizedBox(width: RdSpace.md),
          RdButton(
            id: 'sort-view',
            group: _headerGroup,
            label: 'Sort & view',
            icon: RdIcons.tune,
            onPressed: () => openQuickMenu(context, ref),
          ),
        ],
      ),
    );
  }
}

/// The carousel's platform pills (05 §5.3): the current platform lit; LB/RB
/// or a pill moves to another.
class _PlatformPills extends ConsumerStatefulWidget {
  const _PlatformPills({required this.current, required this.onOpen});

  final int? current;
  final void Function(PlatformTile p, bool forward) onOpen;

  @override
  ConsumerState<_PlatformPills> createState() => _PlatformPillsState();
}

class _PlatformPillsState extends ConsumerState<_PlatformPills> {
  final ScrollController _scroll = ScrollController();
  final GlobalKey _currentKey = GlobalKey();

  @override
  void initState() {
    super.initState();
    // Show the current platform's pill.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final ctx = _currentKey.currentContext;
      if (ctx != null && ctx.mounted) {
        Scrollable.ensureVisible(ctx, alignment: 0.5);
      }
    });
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final platforms = ref.watch(platformsProvider).value ?? const [];
    final c = context.rd;
    final index = platforms.indexWhere((p) => p.id == widget.current);
    void step(int delta) {
      if (platforms.isEmpty) return;
      final n = platforms.length;
      widget.onOpen(
        platforms[((index < 0 ? 0 : index) + delta + n) % n],
        delta > 0,
      );
    }

    return SizedBox(
      height: 52,
      child: Row(
        children: [
          const SizedBox(width: RdSpace.lg),
          _Arrow(icon: RdIcons.back, next: false, onTap: () => step(-1)),
          Expanded(
            child: ListView.separated(
              controller: _scroll,
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(
                horizontal: RdSpace.sm,
                vertical: RdSpace.xs + 2,
              ),
              itemCount: platforms.length,
              separatorBuilder: (_, _) => const SizedBox(width: RdSpace.sm),
              itemBuilder: (context, i) {
                final p = platforms[i];
                final on = p.id == widget.current;
                final color = Color(p.color);
                return NavFocusable(
                  key: on ? _currentKey : null,
                  id: 'pill:${p.id}',
                  group: _pillsGroup,
                  label: p.name,
                  color: color,
                  confirmLabel: 'Open',
                  onConfirm: () => widget.onOpen(p, i > index),
                  radius: context.radii.pill,
                  focusScale: 1.05,
                  child: AnimatedContainer(
                    duration: context.motion.fast,
                    padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      gradient: on ? c.accent : null,
                      color: on ? null : c.chip,
                      borderRadius: BorderRadius.circular(context.radii.pill),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Container(
                          width: 10,
                          height: 10,
                          decoration: BoxDecoration(
                            color: color,
                            shape: BoxShape.circle,
                            border: Border.all(color: c.onArt, width: 1.5),
                          ),
                        ),
                        const SizedBox(width: RdSpace.sm),
                        Text(
                          p.name,
                          style: context.text.labelLarge?.copyWith(
                            color: on ? c.onAccent : c.text,
                          ),
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
          _Arrow(icon: RdIcons.forward, next: true, onTap: () => step(1)),
          const SizedBox(width: RdSpace.lg),
        ],
      ),
    );
  }
}

/// An arrow at either end of the pills: the previous or next platform
/// (LB/RB), tappable.
class _Arrow extends StatelessWidget {
  const _Arrow({required this.icon, required this.next, required this.onTap});

  final IconData icon;
  final bool next;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: next ? 'Next platform' : 'Previous platform',
      child: GestureDetector(
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: Padding(
          padding: const EdgeInsets.all(RdSpace.sm),
          child: RdIconView(icon, size: 20, color: context.rd.textMuted),
        ),
      ),
    );
  }
}
