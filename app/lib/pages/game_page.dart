import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../game/activity_tab.dart';
import '../game/game_header.dart';
import '../game/game_providers.dart';
import '../game/game_tabs.dart';
import '../game/info_tab.dart';
import '../game/launch_animation.dart';
import '../game/media_tab.dart';
import '../game/saves_tab.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../shell/shell_state.dart';
import '../theme/rd_icons.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/game_actions.dart';
import '../widgets/page_states.dart';

export '../game/game_tabs.dart' show GameTab;

/// The game page (design 05 §5.4): the hero header with the primary action,
/// then Cocoon-style tab chips: Info, Saves, Activity and Media.
///
/// Controls: LB/RB keep switching the shell's tabs, as everywhere. The game
/// page's own tabs switch along the chip row (left and right show each tab
/// as focus reaches it) and from the Select quick menu, which also has Play
/// and the favourite. X opens the game's options menu, except on a save
/// version, where it opens that version's menu.
class GamePage extends ConsumerStatefulWidget {
  const GamePage({super.key, required this.route, this.initialTab});

  final GameRoute route;

  /// The tab to open on; otherwise the one last shown for this game while
  /// the app runs, else Info.
  final GameTab? initialTab;

  @override
  ConsumerState<GamePage> createState() => _GamePageState();
}

class _GamePageState extends ConsumerState<GamePage> {
  final GlobalKey _coverKey = GlobalKey();

  @override
  void initState() {
    super.initState();
    final t = widget.initialTab;
    if (t != null) Future.microtask(() => mounted ? _show(t) : null);
  }

  int get _gameId => widget.route.gameId;

  GameTab get tab => ref.read(gameTabProvider(_gameId));

  void _show(GameTab t) => ref.read(gameTabProvider(_gameId).notifier).show(t);

  void _play(GameTile tile) {
    GameActions.of(context).play(
      tile,
      onLaunched: () {
        if (!mounted) return;
        playLaunchAnimation(
          context,
          from: _coverKey,
          name: tile.name,
          color: Color(tile.color),
          coverPath: tile.coverPath,
          platformSlug: tile.platformSlug,
        );
      },
    );
  }

  void _openSibling(GameSibling s, GameTile tile) => ref
      .read(shellProvider.notifier)
      .push(GameRoute(s.id, title: s.name, color: Color(tile.color)));

  Future<void> _pickSibling(List<GameSibling> siblings, GameTile tile) {
    return showRdDialog<void>(
      context,
      scopeId: 'dialog/game-versions',
      maxWidth: 460,
      builder: (context, close) => RdDialogBody(
        title: context.l10n.gameOtherVersions,
        icon: RdIcons.tag,
        message: context.l10n.gameOtherVersionsMessage,
        content: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (i, s) in siblings.indexed)
              Padding(
                padding: const EdgeInsets.only(bottom: RdSpace.sm),
                child: RdButton(
                  id: 'version:${s.id}',
                  label: s.name,
                  icon: RdIcons.tag,
                  group: 'menu',
                  expand: true,
                  autofocus: i == 0,
                  onPressed: () {
                    close();
                    _openSibling(s, tile);
                  },
                ),
              ),
          ],
        ),
      ),
    );
  }

  void _options(GameTile tile) {
    final siblings =
        ref.read(gameFactsProvider(_gameId)).value?.siblings ??
        const <GameSibling>[];
    final l = context.l10n;
    GameActions.of(context).options(
      tile,
      onGamePage: true,
      onPlay: () => _play(tile),
      extra: [
        (
          id: 'save-history',
          label: l.gameSaveHistory,
          icon: RdIcons.history,
          onSelected: () => _show(GameTab.saves),
        ),
        (
          id: 'activity',
          label: l.gamePlayActivity,
          icon: RdIcons.timer,
          onSelected: () => _show(GameTab.activity),
        ),
        if (siblings.isNotEmpty)
          (
            id: 'versions',
            label: l.gameOtherVersionsMenu,
            icon: RdIcons.tag,
            onSelected: () => _pickSibling(siblings, tile),
          ),
      ],
    );
  }

  /// The Select quick menu: the tabs, Play and the favourite.
  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final detail = ref.watch(gameDetailProvider(_gameId)).value;
    if (detail == null) return const [];
    final tile = detail.tile;
    final primary = primaryActionFor(tile.install);
    final l = context.l10n;
    return [
      QuickMenuSection(l.gameMenuShow, [
        QuickMenuChoice<GameTab>(
          id: 'tab',
          label: l.gameMenuTab,
          options: [
            for (final t in GameTab.values)
              QuickMenuOption(t, t.label(l), icon: t.icon),
          ],
          selected: ref.watch(gameTabProvider(_gameId)),
          onSelected: _show,
        ),
      ]),
      QuickMenuSection(l.gameMenuGame, [
        if (primary == PrimaryAction.play)
          QuickMenuAction(
            id: 'play',
            label: l.gamePlay,
            icon: RdIcons.play,
            onSelected: () => _play(tile),
          )
        else if (primary == PrimaryAction.downloadAndPlay)
          QuickMenuAction(
            id: 'download-play',
            label: l.gameDownloadAndPlay,
            icon: RdIcons.cloudDownload,
            onSelected: () =>
                GameActions.of(this.context)
                    .download(tile, playWhenReady: true),
          ),
        QuickMenuToggle(
          id: 'favorite',
          label: l.gameFavourite,
          icon: RdIcons.heart,
          value: tile.favorite,
          onChanged: (v) => GameActions.of(this.context).setFavorite(tile, v),
        ),
        QuickMenuAction(
          id: 'options',
          label: l.gameMoreOptions,
          icon: RdIcons.options,
          onSelected: () => _options(tile),
        ),
      ]),
    ];
  }

  bool _onCommand(NavCommand command, GameDetail? detail) {
    // X anywhere on the page (except where something has its own options,
    // such as a save version) opens the game's options menu.
    if (command == NavCommand.options && detail != null) {
      _options(detail.tile);
      return true;
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final detail = ref.watch(gameDetailProvider(_gameId));
    final tab = ref.watch(gameTabProvider(_gameId));
    final facts = ref.watch(gameFactsProvider(_gameId)).value;
    final history = ref.watch(saveHistoryProvider(_gameId)).value;
    final conflicts = history?.conflicts.length ?? 0;
    return NavScope(
      scopeId: widget.route.scopeId,
      groups: const {
        'actions': NavGroupRules.row(),
        gameTabGroup: NavGroupRules.row(),
        'weeks': NavGroupRules.row(),
        'shots': NavGroupRules.row(),
      },
      onCommand: (c) => _onCommand(c, detail.value),
      child: QuickMenuSource(
        title: widget.route.title,
        builder: _menu,
        child: ShellHintScope(
          hints: [ShellHint(NavCommand.select, context.l10n.hintTabs)],
          child: detail.when(
            skipLoadingOnRefresh: true,
            loading: () => const PageLoading(),
            error: (e, _) => PageError(
              error: e,
              onRetry: () => ref.invalidate(gameDetailProvider(_gameId)),
            ),
            data: (d) => CustomScrollView(
              key: PageStorageKey('${widget.route.scopeId}/scroll'),
              slivers: [
                SliverToBoxAdapter(
                  child: GameHeader(
                    detail: d,
                    facts: facts,
                    coverKey: _coverKey,
                    onPlay: () => _play(d.tile),
                    onOptions: () => _options(d.tile),
                  ),
                ),
                SliverPadding(
                  padding: const EdgeInsets.fromLTRB(
                    RdSpace.xl,
                    RdSpace.lg,
                    RdSpace.xl,
                    0,
                  ),
                  sliver: SliverToBoxAdapter(
                    child: GameTabBar(
                      tab: tab,
                      onChanged: _show,
                      badges: {
                        if (conflicts > 0)
                          GameTab.saves: GameTabBadge(
                            count: conflicts,
                            alert: true,
                          ),
                      },
                    ),
                  ),
                ),
                SliverPadding(
                  padding: const EdgeInsets.all(RdSpace.xl),
                  sliver: SliverToBoxAdapter(
                    child: AnimatedSwitcher(
                      duration: context.motion.medium,
                      switchInCurve: context.motion.curve,
                      layoutBuilder: (current, previous) => Stack(
                        alignment: Alignment.topCenter,
                        children: [...previous, ?current],
                      ),
                      child: KeyedSubtree(
                        key: ValueKey(tab),
                        child: switch (tab) {
                          GameTab.info => GameInfoTab(
                            detail: d,
                            facts: facts,
                            onOpenSibling: (s) => _openSibling(s, d.tile),
                          ),
                          GameTab.saves => GameSavesTab(gameId: _gameId),
                          GameTab.activity => GameActivityTab(gameId: _gameId),
                          GameTab.media => GameMediaTab(
                            detail: d,
                            facts: facts,
                          ),
                        },
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
