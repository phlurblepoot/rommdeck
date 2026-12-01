import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'conflict_dialog.dart';
import 'dialogs.dart';
import '../theme/rd_icons.dart';

/// An extra entry for a game's options menu (Home adds "Edit Home").
typedef GameMenuItem = ({
  String id,
  String label,
  IconData icon,
  VoidCallback onSelected,
});

/// The play flow (design 03 §3.11, 04): ask the core to launch, then react to
/// what it says. Session start and end arrive later as events.
class GameActions {
  GameActions._(this._container, this._navigator);

  /// Captures what the flow needs up front, so it keeps working after the
  /// widget that started it is rebuilt or disposed.
  factory GameActions.of(BuildContext context) => GameActions._(
    ProviderScope.containerOf(context, listen: false),
    Navigator.of(context, rootNavigator: true),
  );

  final ProviderContainer _container;
  final NavigatorState _navigator;

  RommBridge get _bridge => _container.read(bridgeProvider);
  BuildContext get _context => _navigator.context;

  void _toast(NoticeLevel level, LocalizedText text) =>
      _container.read(toastProvider.notifier).showText(level, text);

  AppLocalizations get _l => AppLocalizations.of(_context);

  /// [onLaunched] runs when the emulator has started (the game page's
  /// launch animation).
  Future<void> play(GameTile tile, {VoidCallback? onLaunched}) async {
    try {
      final outcome = await _bridge.playGame(tile.id);
      await _handle(tile, outcome, onLaunched: onLaunched);
    } catch (e) {
      _toast(
        NoticeLevel.error,
        (l) => l.errorCouldNotStart(tile.name, describeError(e)),
      );
    }
  }

  Future<void> _handle(
    GameTile tile,
    PlayOutcome outcome, {
    VoidCallback? onLaunched,
  }) async {
    if (!_navigator.mounted) return;
    switch (outcome) {
      case PlayOutcome_Launched():
        onLaunched?.call();
      case PlayOutcome_NeedsDownload():
        final l = _l;
        final ok = await confirmDialog(
          _context,
          scopeId: 'dialog/needs-download',
          title: l.needsDownloadTitle(tile.name),
          message: l.needsDownloadMessage(tile.name),
          confirmLabel: l.gameDownloadAndPlay,
          icon: RdIcons.cloudDownload,
        );
        if (ok) await download(tile, playWhenReady: true);
      case PlayOutcome_NeedsEmulator(:final platformName):
        await showRdDialog<void>(
          _context,
          scopeId: 'dialog/needs-emulator',
          builder: (context, close) => RdDialogBody(
            title: context.l10n.needsEmulatorTitle(platformName),
            icon: RdIcons.noEmulator,
            iconColor: context.rd.warning,
            message: context.l10n.needsEmulatorMessage(platformName),
            actions: [
              RdButton(
                id: 'settings',
                label: context.l10n.needsEmulatorOpenSettings,
                onPressed: () {
                  close();
                  _container
                      .read(shellProvider.notifier)
                      .selectTab(ShellTab.settings);
                },
              ),
              RdButton(
                id: 'ok',
                label: context.l10n.commonOk,
                kind: RdButtonKind.primary,
                autofocus: true,
                onPressed: close,
              ),
            ],
          ),
        );
      case PlayOutcome_Conflict(:final conflict):
        await resolve(conflict, tile: tile, onLaunched: onLaunched);
      case PlayOutcome_Error(:final error):
        _toast(NoticeLevel.error, (l) => launchErrorText(l, error));
    }
  }

  /// Shows the conflict prompt and sends the answer to the core. Only a
  /// conflict that stopped a launch starts the game afterwards; one found
  /// at session end (or in the background) is just answered.
  Future<void> resolve(
    ConflictInfo conflict, {
    GameTile? tile,
    VoidCallback? onLaunched,
  }) async {
    if (!_navigator.mounted) return;
    final choice = await showConflictDialog(_context, conflict);
    if (choice == null) return;
    try {
      if (tile == null && conflict.context != 'pre_launch') {
        await _bridge.resolveSyncConflict(conflict.id, choice);
        _container.invalidate(pendingConflictsProvider);
        _container.invalidate(gameDetailProvider(conflict.gameId));
        return;
      }
      final outcome = await _bridge.resolveConflict(conflict.id, choice);
      _container.invalidate(pendingConflictsProvider);
      _container.invalidate(gameDetailProvider(conflict.gameId));
      if (tile != null) await _handle(tile, outcome, onLaunched: onLaunched);
    } catch (e) {
      _toast(
        NoticeLevel.error,
        (l) => l.errorCouldNotResolveConflict(describeError(e)),
      );
    }
  }

  Future<void> download(GameTile tile, {bool playWhenReady = false}) async {
    try {
      await _bridge.downloadGame(tile.id, playWhenReady: playWhenReady);
      _container.invalidate(downloadsProvider);
      _toast(
        NoticeLevel.info,
        (l) => playWhenReady
            ? l.toastDownloadingThenPlay(tile.name)
            : l.toastDownloading(tile.name),
      );
    } catch (e) {
      _toast(
        NoticeLevel.error,
        (l) => l.errorCouldNotDownload(tile.name, describeError(e)),
      );
    }
  }

  Future<void> setFavorite(GameTile tile, bool favorite) async {
    try {
      await _bridge.setFavorite(tile.id, favorite);
      _container.invalidate(gameDetailProvider(tile.id));
    } catch (e) {
      _toast(
        NoticeLevel.error,
        (l) => l.errorCouldNotUpdateFavourites(describeError(e)),
      );
    }
  }

  /// Runs [action]; on failure says [failure] with the error's detail.
  Future<void> _run(
    Future<void> Function() action,
    String Function(AppLocalizations l, String error) failure,
  ) async {
    try {
      await action();
      _container.invalidate(downloadsProvider);
    } catch (e) {
      _toast(NoticeLevel.error, (l) => failure(l, describeError(e)));
    }
  }

  Future<void> pause(int gameId) => _run(
    () => _bridge.downloadPause(gameId),
    (l, e) => l.errorCouldNotPause(e),
  );
  Future<void> resume(int gameId) => _run(
    () => _bridge.downloadResume(gameId),
    (l, e) => l.errorCouldNotResume(e),
  );
  Future<void> cancel(int gameId) => _run(
    () => _bridge.downloadCancel(gameId),
    (l, e) => l.errorCouldNotCancel(e),
  );

  Future<void> uninstall(GameTile tile) async {
    final l = _l;
    final ok = await confirmDialog(
      _context,
      scopeId: 'dialog/uninstall',
      title: l.uninstallTitle(tile.name),
      message: l.uninstallMessage,
      confirmLabel: l.uninstallConfirm,
      icon: RdIcons.delete,
      danger: true,
    );
    if (ok) {
      await _run(
        () => _bridge.uninstallGame(tile.id),
        (l, e) => l.errorCouldNotDelete(tile.name, e),
      );
    }
  }

  void openGame(GameTile tile) => _container
      .read(shellProvider.notifier)
      .push(GameRoute(tile.id, title: tile.name, color: Color(tile.color)));

  /// The options menu for a game (X), with [extra] entries at the end.
  Future<void> options(
    GameTile tile, {
    bool onGamePage = false,
    List<GameMenuItem> extra = const [],
    VoidCallback? onPlay,
  }) async {
    final install = tile.install;
    final installed =
        install is InstallStatus_Installed || install is InstallStatus_Orphaned;
    final downloading =
        install is InstallStatus_Downloading || install is InstallStatus_Queued;
    final paused = install is InstallStatus_Paused;
    await showRdDialog<void>(
      _context,
      scopeId: 'dialog/game-options',
      maxWidth: 420,
      builder: (context, close) {
        Widget item(
          String id,
          String label,
          IconData icon,
          VoidCallback action, {
          bool autofocus = false,
        }) {
          return Padding(
            padding: const EdgeInsets.only(bottom: RdSpace.sm),
            child: RdButton(
              id: id,
              label: label,
              icon: icon,
              group: 'menu',
              expand: true,
              autofocus: autofocus,
              onPressed: () {
                close();
                action();
              },
            ),
          );
        }

        final l = context.l10n;
        return RdDialogBody(
          title: tile.name,
          icon: RdIcons.options,
          content: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (installed)
                item(
                  'play',
                  l.gamePlay,
                  RdIcons.play,
                  onPlay ?? () => play(tile),
                  autofocus: true,
                )
              else if (!downloading && !paused)
                item(
                  'download-play',
                  l.gameDownloadAndPlay,
                  RdIcons.cloudDownload,
                  () => download(tile, playWhenReady: true),
                  autofocus: true,
                ),
              if (downloading)
                item(
                  'pause',
                  l.gamePauseDownload,
                  RdIcons.pause,
                  () => pause(tile.id),
                  autofocus: true,
                ),
              if (paused)
                item(
                  'resume',
                  l.gameResumeDownload,
                  RdIcons.play,
                  () => resume(tile.id),
                  autofocus: true,
                ),
              if (downloading || paused)
                item(
                  'cancel',
                  l.gameCancelDownload,
                  RdIcons.close,
                  () => cancel(tile.id),
                ),
              if (!installed && !downloading && !paused)
                item(
                  'download',
                  l.gameDownloadOnly,
                  RdIcons.download,
                  () => download(tile),
                ),
              item(
                'favorite',
                tile.favorite ? l.gameRemoveFavourite : l.gameAddFavourite,
                tile.favorite ? RdIcons.heartBroken : RdIcons.heart,
                () => setFavorite(tile, !tile.favorite),
              ),
              if (!onGamePage)
                item(
                  'details',
                  l.gameDetails,
                  RdIcons.info,
                  () => openGame(tile),
                ),
              if (installed)
                item(
                  'delete',
                  l.gameDeleteFromDevice,
                  RdIcons.delete,
                  () => uninstall(tile),
                ),
              for (final e in extra) item(e.id, e.label, e.icon, e.onSelected),
            ],
          ),
        );
      },
    );
  }
}

/// The primary action for a game, following its install state.
enum PrimaryAction { play, downloadAndPlay, downloading, resume }

PrimaryAction primaryActionFor(InstallStatus install) => switch (install) {
  InstallStatus_Installed() || InstallStatus_Orphaned() => PrimaryAction.play,
  InstallStatus_Downloading() ||
  InstallStatus_Queued() => PrimaryAction.downloading,
  InstallStatus_Paused() => PrimaryAction.resume,
  _ => PrimaryAction.downloadAndPlay,
};

/// Options-menu callback for a tile, for use in lists.
VoidCallback gameOptionsCallback(BuildContext context, GameTile tile) =>
    () => GameActions.of(context).options(tile);

/// Open-callback for a tile, for use in lists.
VoidCallback openGameCallback(WidgetRef ref, GameTile tile) =>
    () => ref
        .read(shellProvider.notifier)
        .push(GameRoute(tile.id, title: tile.name, color: Color(tile.color)));
