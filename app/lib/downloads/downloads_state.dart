import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../core/providers.dart';

/// The Downloads page's data (design 05 §5.5). The core orders everything:
/// the queue (running, waiting, failed), each folder's games (largest
/// first) and "Free up space" (untouched longest first).

/// Installed games by library folder, reloaded when installs change.
final storageProvider = FutureProvider<StorageOverview>((ref) {
  ref.watch(libraryEpochProvider);
  return ref.watch(bridgeProvider).storageOverview();
});

/// "Free up space"'s installs, reloaded when installs change.
final freeUpProvider = FutureProvider<List<InstalledGame>>((ref) {
  ref.watch(libraryEpochProvider);
  return ref.watch(bridgeProvider).freeUpCandidates();
});

/// The queue's parts as the page shows them.
@immutable
class QueueParts {
  const QueueParts(this.running, this.waiting, this.failed);

  factory QueueParts.of(List<DownloadItem> queue) => QueueParts(
    [
      for (final d in queue)
        if (isRunning(d)) d,
    ],
    [
      for (final d in queue)
        if (isWaiting(d)) d,
    ],
    [
      for (final d in queue)
        if (d.state == DownloadState.failed) d,
    ],
  );

  /// Downloading, checking or unpacking: on top, not movable.
  final List<DownloadItem> running;

  /// Queued or paused, in the order they will start: these move.
  final List<DownloadItem> waiting;
  final List<DownloadItem> failed;

  static bool isWaiting(DownloadItem d) =>
      d.state == DownloadState.queued || d.state == DownloadState.paused;

  static bool isRunning(DownloadItem d) =>
      !isWaiting(d) && d.state != DownloadState.failed;
}

/// Grab-and-move for the waiting downloads, like Home's edit mode: A on a
/// row's handle picks it up, Up and Down move it among the waiting games
/// (the others slide aside), A puts it down and B puts it back. Dragging the
/// handle does the same. Only putting it down asks the core to reorder; the
/// new order shows until the queue reloads with it.
class QueueReorder extends ChangeNotifier {
  int? _grabbed;
  List<int>? _order;
  List<int> _before = const [];
  bool _settling = false;

  /// The game being moved.
  int? get grabbed => _grabbed;

  /// Picks [game] up from the [waiting] order.
  void pickUp(List<int> waiting, int game) {
    if (!waiting.contains(game)) return;
    _grabbed = game;
    _before = List.of(waiting);
    _order = List.of(waiting);
    _settling = false;
    notifyListeners();
  }

  /// Moves the grabbed game [delta] places (negative is up). Returns
  /// whether it moved.
  bool move(int delta) {
    final order = _order;
    final game = _grabbed;
    if (order == null || game == null) return false;
    final from = order.indexOf(game);
    final to = (from + delta).clamp(0, order.length - 1);
    if (to == from) return false;
    order
      ..removeAt(from)
      ..insert(to, game);
    notifyListeners();
    return true;
  }

  /// Puts the grabbed game down: the move to send to the core, or null when
  /// it is back where it was.
  ({int game, int position})? place() {
    final game = _grabbed;
    final order = _order;
    if (game == null || order == null) return null;
    _grabbed = null;
    final changed = !listEquals(order, _before);
    _settling = changed;
    if (!changed) _order = null;
    notifyListeners();
    return changed ? (game: game, position: order.indexOf(game)) : null;
  }

  /// Puts the grabbed game back where it was.
  void cancel() {
    if (_grabbed == null) return;
    _grabbed = null;
    _order = null;
    notifyListeners();
  }

  /// The core has the new order (or refused it): show the queue as it is.
  void settled() {
    if (!_settling) return;
    _settling = false;
    _order = null;
    notifyListeners();
  }

  /// The waiting games in the order to show: the one being arranged while
  /// grabbed or settling, else the core's. Games that left the queue
  /// meanwhile drop out; new ones join at the end.
  List<int> arrange(List<int> waiting) {
    final order = _order;
    if (order == null) return waiting;
    return [
      for (final g in order)
        if (waiting.contains(g)) g,
      for (final g in waiting)
        if (!order.contains(g)) g,
    ];
  }
}
