import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/input_mode.dart';
import '../nav/nav_controller.dart';
import '../shell/shell_state.dart';
import 'bridge.dart';
import 'config.dart';
import 'platform_services.dart';

export 'bridge.dart';

// ---------- Services ----------

/// The Rust core. Overridden in `main` with [RustBridge] and in tests with a fake.
final bridgeProvider = Provider<RommBridge>(
  (ref) => throw UnimplementedError('bridgeProvider is not overridden'),
);

final platformServicesProvider = Provider<PlatformServices>(
  (ref) => const ChannelPlatformServices(),
);

/// The status `appStart` returned. Overridden in `main`.
final initialStatusProvider = Provider<AppStatus>(
  (ref) => throw UnimplementedError('initialStatusProvider is not overridden'),
);

final navControllerProvider = Provider<NavController>((ref) {
  final controller = NavController();
  ref.onDispose(controller.dispose);
  return controller;
});

// ---------- App status ----------

class StatusNotifier extends Notifier<AppStatus> {
  @override
  AppStatus build() => ref.read(initialStatusProvider);

  void set(AppStatus status) => state = status;

  Future<void> refresh() async {
    final status = await ref.read(bridgeProvider).status();
    if (ref.mounted) state = status;
  }
}

final statusProvider = NotifierProvider<StatusNotifier, AppStatus>(
  StatusNotifier.new,
);

// ---------- Library ----------

/// Bumped when what Home shows may have changed (library, installs, sync,
/// sessions), so Home reloads its layout in place (`home/home_controller`).
class HomeEpoch extends Notifier<int> {
  @override
  int build() => 0;

  void bump() => state++;
}

final homeEpochProvider = NotifierProvider<HomeEpoch, int>(HomeEpoch.new);

final platformsProvider = FutureProvider<List<PlatformTile>>(
  (ref) => ref.watch(bridgeProvider).platforms(),
);

final gameDetailProvider = FutureProvider.family<GameDetail, int>(
  (ref, gameId) => ref.watch(bridgeProvider).gameDetail(gameId),
);

/// Bumped whenever library data changes, so open game lists reload in place.
class LibraryEpoch extends Notifier<int> {
  @override
  int build() => 0;

  void bump() => state++;
}

final libraryEpochProvider = NotifierProvider<LibraryEpoch, int>(
  LibraryEpoch.new,
);

@immutable
class LibraryPagerState {
  const LibraryPagerState({this.total, this.items = const {}, this.error});

  /// Null until the first page arrives.
  final int? total;
  final Map<int, GameTile> items;
  final Object? error;

  LibraryPagerState copyWith({
    int? total,
    Map<int, GameTile>? items,
    Object? error,
  }) => LibraryPagerState(
    total: total ?? this.total,
    items: items ?? this.items,
    error: error,
  );
}

/// A virtualised view of one library query: pages are fetched with
/// `libraryPage` as the list scrolls to them, and reloaded in place when the
/// library changes.
class LibraryPager extends Notifier<LibraryPagerState> {
  LibraryPager(this.query);

  final LibraryQuery query;
  final Set<int> _loaded = {};
  final Set<int> _loading = {};
  int _generation = 0;

  @override
  LibraryPagerState build() {
    ref.listen(libraryEpochProvider, (_, _) => _reload());
    _loaded.clear();
    _loading.clear();
    _generation++;
    Future.microtask(() => ensureIndex(0));
    return const LibraryPagerState();
  }

  /// The tile at [index], or null while its page loads.
  GameTile? itemAt(int index) {
    final tile = state.items[index];
    if (tile == null) ensureIndex(index);
    return tile;
  }

  void ensureIndex(int index) {
    final page = index ~/ kLibraryPageSize;
    if (_loaded.contains(page) || _loading.contains(page)) return;
    unawaited(_fetch(page, _generation));
  }

  Future<void> _fetch(int page, int generation) async {
    _loading.add(page);
    try {
      final result = await ref
          .read(bridgeProvider)
          .libraryPage(query, page * kLibraryPageSize, kLibraryPageSize);
      if (!ref.mounted || generation != _generation) return;
      final items = Map<int, GameTile>.of(state.items);
      for (var i = 0; i < result.items.length; i++) {
        items[result.offset + i] = result.items[i];
      }
      // Drop stale entries past the end when the list shrank.
      items.removeWhere((k, _) => k >= result.total);
      _loaded.add(page);
      state = LibraryPagerState(total: result.total, items: items);
    } catch (e) {
      if (ref.mounted && generation == _generation) {
        state = state.copyWith(error: e);
      }
    } finally {
      _loading.remove(page);
    }
  }

  void _reload() {
    final pages = _loaded.isEmpty ? {0} : Set<int>.of(_loaded);
    _loaded.clear();
    _generation++;
    for (final p in pages) {
      unawaited(_fetch(p, _generation));
    }
  }
}

final libraryPagerProvider = NotifierProvider.autoDispose
    .family<LibraryPager, LibraryPagerState, LibraryQuery>(LibraryPager.new);

// ---------- Downloads ----------

final downloadsProvider = FutureProvider<List<DownloadItem>>(
  (ref) => ref.watch(bridgeProvider).downloads(),
);

/// A download's bytes, with its speed and time left once the core knows
/// them.
typedef LiveProgress = ({
  BigInt received,
  BigInt total,
  BigInt? bytesPerSec,
  BigInt? etaSecs,
});

/// Live byte counts from `DownloadProgress` events, keyed by game id.
class DownloadProgressNotifier extends Notifier<Map<int, LiveProgress>> {
  @override
  Map<int, LiveProgress> build() => const {};

  void update(
    int gameId,
    BigInt received,
    BigInt total, {
    BigInt? bytesPerSec,
    BigInt? etaSecs,
  }) {
    state = {
      ...state,
      gameId: (
        received: received,
        total: total,
        bytesPerSec: bytesPerSec,
        etaSecs: etaSecs,
      ),
    };
  }

  void clear(int gameId) {
    if (!state.containsKey(gameId)) return;
    state = Map.of(state)..remove(gameId);
  }
}

final downloadProgressProvider =
    NotifierProvider<DownloadProgressNotifier, Map<int, LiveProgress>>(
      DownloadProgressNotifier.new,
    );

/// Fraction done for a game: live progress first, then the tile's status.
double? progressFor(Map<int, LiveProgress> live, GameTile tile) {
  final p = live[tile.id];
  if (p != null && p.total > BigInt.zero) return p.received / p.total;
  return switch (tile.install) {
    InstallStatus_Downloading(:final progress) => progress,
    InstallStatus_Paused(:final progress) => progress,
    InstallStatus_Queued() => 0,
    _ => null,
  };
}

// ---------- Settings ----------

final settingsProvider = FutureProvider<SettingsModel>(
  (ref) => ref.watch(bridgeProvider).settings(),
);

final pendingConflictsProvider = FutureProvider<List<ConflictInfo>>(
  (ref) => ref.watch(bridgeProvider).pendingConflicts(),
);

// ---------- Sessions, conflicts and notices ----------

@immutable
class PlaySession {
  const PlaySession(this.gameId, this.started);

  final int gameId;
  final DateTime started;
}

class SessionNotifier extends Notifier<PlaySession?> {
  @override
  PlaySession? build() => null;

  void start(int gameId) => state = PlaySession(gameId, DateTime.now());

  void end(int gameId) {
    if (state?.gameId == gameId) state = null;
  }

  void dismiss() => state = null;
}

final sessionProvider = NotifierProvider<SessionNotifier, PlaySession?>(
  SessionNotifier.new,
);

/// A conflict found outside a launch that the shell should ask about.
class ConflictPromptNotifier extends Notifier<ConflictInfo?> {
  @override
  ConflictInfo? build() => null;

  void ask(ConflictInfo conflict) => state = conflict;
  void clear() => state = null;
}

final conflictPromptProvider =
    NotifierProvider<ConflictPromptNotifier, ConflictInfo?>(
      ConflictPromptNotifier.new,
    );

@immutable
class ToastMessage {
  const ToastMessage(this.id, this.level, this.text);

  final int id;
  final NoticeLevel level;

  /// Worded when drawn, in the language shown (05 §5.10).
  final LocalizedText text;
}

class ToastNotifier extends Notifier<List<ToastMessage>> {
  int _next = 0;

  @override
  List<ToastMessage> build() => const [];

  /// A message already worded (from a widget's `context.l10n`).
  void show(NoticeLevel level, String message) =>
      showText(level, (_) => message);

  /// A message worded when it is drawn (code without a context).
  void showText(NoticeLevel level, LocalizedText text) {
    final toast = ToastMessage(_next++, level, text);
    // Keep at most three on screen.
    final list = [...state, toast];
    state = list.length > 3 ? list.sublist(list.length - 3) : list;
  }

  void dismiss(int id) => state = state.where((t) => t.id != id).toList();
}

final toastProvider = NotifierProvider<ToastNotifier, List<ToastMessage>>(
  ToastNotifier.new,
);

// ---------- The event router ----------

/// Subscribes once to the core's event stream and fans events out to state.
final eventRouterProvider = Provider<EventRouter>((ref) {
  final router = EventRouter(ref);
  ref.onDispose(router.dispose);
  return router;
});

class EventRouter {
  EventRouter(this._ref) {
    _sub = _ref.read(bridgeProvider).events().listen(handle);
  }

  final Ref _ref;
  late final StreamSubscription<AppEvent> _sub;

  void handle(AppEvent event) {
    final ref = _ref;
    switch (event) {
      case AppEvent_LibraryChanged():
        _libraryChanged();
      case AppEvent_StatusChanged(:final status):
        ref.read(statusProvider.notifier).set(status);
      case AppEvent_DownloadProgress(
        :final gameId,
        :final received,
        :final total,
        :final bytesPerSec,
        :final etaSecs,
      ):
        ref
            .read(downloadProgressProvider.notifier)
            .update(
              gameId,
              received,
              total,
              bytesPerSec: bytesPerSec,
              etaSecs: etaSecs,
            );
        final queue = ref.read(downloadsProvider).value;
        if (queue != null && !queue.any((d) => d.game.id == gameId)) {
          ref.invalidate(downloadsProvider);
        }
      case AppEvent_InstallChanged(:final gameId):
        ref.invalidate(downloadsProvider);
        ref.invalidate(gameDetailProvider(gameId));
        ref.read(homeEpochProvider.notifier).bump();
        ref.invalidate(platformsProvider);
        ref.read(libraryEpochProvider.notifier).bump();
        unawaited(_clearFinishedProgress(gameId));
      case AppEvent_DownloadFinished(:final gameName):
        // The queue and the game refresh on its InstallChanged; this is
        // the notice (and the `download_done` sound, `UiSounds`).
        ref
            .read(toastProvider.notifier)
            .showText(NoticeLevel.success, (l) => l.toastGameReady(gameName));
      case AppEvent_SyncChanged(:final gameId):
        if (gameId != null) {
          ref.invalidate(gameDetailProvider(gameId));
        } else {
          ref.invalidate(gameDetailProvider);
        }
        ref.read(homeEpochProvider.notifier).bump();
        ref.invalidate(pendingConflictsProvider);
        ref.read(libraryEpochProvider.notifier).bump();
      case AppEvent_ConflictDetected(:final conflict):
        ref.invalidate(pendingConflictsProvider);
        if (conflict.context == 'background') {
          ref
              .read(toastProvider.notifier)
              .showText(
                NoticeLevel.warning,
                (l) => l.toastSaveConflict(conflict.gameName),
              );
        } else {
          ref.read(conflictPromptProvider.notifier).ask(conflict);
        }
      case AppEvent_SessionStarted(:final gameId):
        ref.read(sessionProvider.notifier).start(gameId);
      case AppEvent_SessionEnded(:final gameId):
        ref.read(sessionProvider.notifier).end(gameId);
        ref.invalidate(gameDetailProvider(gameId));
        ref.read(homeEpochProvider.notifier).bump();
      case AppEvent_Notice(:final level, :final notice):
        ref
            .read(toastProvider.notifier)
            .showText(level, (l) => noticeText(l, notice));
      case AppEvent_Nav(:final action):
        InputModes.note(InputMode.controller);
        ref.read(navControllerProvider).handle(navCommandFor(action));
      case AppEvent_DeviceStatusChanged(:final status):
        ref.read(deviceStatusProvider.notifier).set(status);
      case AppEvent_ControllerChanged(:final controller):
        ref.read(controllerProvider.notifier).set(controller);
    }
  }

  void _libraryChanged() {
    _ref.read(homeEpochProvider.notifier).bump();
    _ref.invalidate(platformsProvider);
    _ref.invalidate(gameDetailProvider);
    _ref.read(libraryEpochProvider.notifier).bump();
  }

  Future<void> _clearFinishedProgress(int gameId) async {
    final list = await _ref.read(downloadsProvider.future);
    if (!list.any((d) => d.game.id == gameId)) {
      _ref.read(downloadProgressProvider.notifier).clear(gameId);
    }
  }

  void dispose() => _sub.cancel();
}

/// Maps the input hub's normalised actions to UI commands.
NavCommand navCommandFor(NavAction action) => switch (action) {
  NavAction.up => NavCommand.up,
  NavAction.down => NavCommand.down,
  NavAction.left => NavCommand.left,
  NavAction.right => NavCommand.right,
  NavAction.confirm => NavCommand.confirm,
  NavAction.back => NavCommand.back,
  NavAction.options => NavCommand.options,
  NavAction.search => NavCommand.search,
  NavAction.tabPrev => NavCommand.tabPrev,
  NavAction.tabNext => NavCommand.tabNext,
  NavAction.panelLeft => NavCommand.panelLeft,
  NavAction.panelRight => NavCommand.panelRight,
  NavAction.start => NavCommand.start,
  NavAction.select => NavCommand.select,
  // Screen swap belongs to multi-display (Milestone 3); nothing to do here yet.
  NavAction.swapScreens => NavCommand.select,
  NavAction.letterPrev => NavCommand.letterPrev,
  NavAction.letterNext => NavCommand.letterNext,
};
