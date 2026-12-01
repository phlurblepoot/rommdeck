import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../core/providers.dart';
import 'game_tabs.dart';

/// The game page's data (design 05 §5.4). Each waits for [gameDetailProvider]
/// first: opening a game page asks the server for its detail and play
/// sessions once per run, and these read what that brought in. They reload
/// whenever the detail does (sync, install and session events invalidate
/// it, see `EventRouter`).

/// The Info tab's facts and the header's play times.
final gameFactsProvider = FutureProvider.autoDispose.family<GameFacts, int>((
  ref,
  gameId,
) async {
  final bridge = ref.watch(bridgeProvider);
  await ref.watch(gameDetailProvider(gameId).future);
  return bridge.gameFacts(gameId);
});

/// The Saves tab: slots, versions, conflicts.
final saveHistoryProvider = FutureProvider.autoDispose.family<SaveHistory, int>(
  (ref, gameId) async {
    final bridge = ref.watch(bridgeProvider);
    await ref.watch(gameDetailProvider(gameId).future);
    return bridge.saveHistory(gameId);
  },
);

/// Weeks the Activity graph shows.
const activityWeeks = 12;

/// The Activity tab: this device's sessions and the weekly graph, in the
/// time zone the OS reports now.
final gameActivityProvider = FutureProvider.autoDispose
    .family<GameActivity, int>((ref, gameId) async {
      final bridge = ref.watch(bridgeProvider);
      await ref.watch(gameDetailProvider(gameId).future);
      return bridge.gameActivity(
        gameId,
        utcOffsetMinutes: DateTime.now().timeZoneOffset.inMinutes,
        weeks: activityWeeks,
      );
    });

/// The tab a game's page shows. Remembered per game while the app runs, so
/// coming back to a game shows the tab it was left on.
class GameTabNotifier extends Notifier<GameTab> {
  GameTabNotifier(this.gameId);

  final int gameId;

  @override
  GameTab build() => GameTab.info;

  void show(GameTab tab) => state = tab;
}

final gameTabProvider = NotifierProvider.family<GameTabNotifier, GameTab, int>(
  GameTabNotifier.new,
);
