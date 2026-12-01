import 'dart:async';
import 'dart:io' show Platform;
import 'dart:ui' show PlatformDispatcher;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';

/// The kind of device Home's size class is chosen for. TVs are not told
/// apart yet.
HomeDeviceKind homeDeviceKind() => Platform.isAndroid || Platform.isIOS
    ? HomeDeviceKind.mobile
    : HomeDeviceKind.desktop;

const Object _keep = Object();

/// What Home shows and how it is being edited (design 05 §5.2). The layout,
/// its rules and its storage are the core's; this holds the latest copy and
/// the edit-mode state of the screen.
@immutable
class HomeState {
  const HomeState({
    required this.sizeClass,
    this.layout,
    this.error,
    this.editing = false,
    this.grabbed,
  });

  final HomeSizeClass sizeClass;

  /// Null until the first load.
  final HomeLayoutModel? layout;

  /// Why the layout could not be loaded.
  final Object? error;

  /// Edit mode (X → Edit Home).
  final bool editing;

  /// The tile being moved with the controller, if any.
  final String? grabbed;

  HomeState copyWith({
    HomeLayoutModel? layout,
    Object? error = _keep,
    bool? editing,
    Object? grabbed = _keep,
  }) => HomeState(
    sizeClass: sizeClass,
    layout: layout ?? this.layout,
    error: identical(error, _keep) ? this.error : error,
    editing: editing ?? this.editing,
    grabbed: identical(grabbed, _keep) ? this.grabbed : grabbed as String?,
  );

  HomeTile? tile(String id) =>
      layout?.tiles.where((t) => t.id == id).firstOrNull;
}

/// Drives Home: loads the size class's layout and sends edits to the core
/// one at a time, in order.
class HomeController extends Notifier<HomeState> {
  Future<void> _queue = Future.value();

  /// The grabbed tile has moved since it was grabbed: later moves join the
  /// same undo step.
  bool _grabMoved = false;

  @override
  HomeState build() {
    ref.listen(homeEpochProvider, (_, _) => refresh());
    // A first guess from the window; HomePage confirms it from its context.
    final view = PlatformDispatcher.instance.implicitView;
    final side = view == null
        ? 0.0
        : (view.physicalSize / view.devicePixelRatio).shortestSide;
    final sizeClass = ref
        .read(bridgeProvider)
        .homeSizeClass(homeDeviceKind(), side);
    Future.microtask(refresh);
    return HomeState(sizeClass: sizeClass);
  }

  RommBridge get _bridge => ref.read(bridgeProvider);

  /// Runs a call that returns a new layout after the earlier ones. A load
  /// that fails shows on the page; a failed edit shows as a toast.
  Future<void> _run(
    Future<HomeLayoutModel> Function(RommBridge bridge, HomeSizeClass c) call, {
    String Function(AppLocalizations l, String error)? failure,
  }) {
    final next = _queue.then((_) async {
      if (!ref.mounted) return;
      final sizeClass = state.sizeClass;
      try {
        final layout = await call(_bridge, sizeClass);
        if (!ref.mounted || state.sizeClass != sizeClass) return;
        final grabbed = state.grabbed;
        state = state.copyWith(
          layout: layout,
          error: null,
          grabbed: layout.tiles.any((t) => t.id == grabbed) ? grabbed : null,
        );
      } catch (e) {
        if (!ref.mounted) return;
        if (failure == null) {
          state = state.copyWith(error: e);
        } else {
          ref
              .read(toastProvider.notifier)
              .showText(NoticeLevel.error, (l) => failure(l, describeError(e)));
        }
      }
    });
    _queue = next;
    return next;
  }

  /// Load (or reload) the layout.
  Future<void> refresh() => _run((b, c) => b.homeLayout(c));

  /// Home measured its screen: switch layouts if the class differs.
  void setSizeClass(HomeSizeClass sizeClass) {
    if (sizeClass == state.sizeClass) return;
    state = HomeState(sizeClass: sizeClass, editing: state.editing);
    refresh();
  }

  // ---------- Edit mode ----------

  void startEditing() => state = state.copyWith(editing: true);

  void stopEditing() => state = state.copyWith(editing: false, grabbed: null);

  /// Pick a tile up to move it with the controller.
  void grab(String id) {
    _grabMoved = false;
    state = state.copyWith(editing: true, grabbed: id);
  }

  void drop() => state = state.copyWith(grabbed: null);

  Future<void> edit(HomeEdit edit, {bool continues = false}) => _run(
    (b, c) => b.homeEdit(c, edit, continues: continues),
    failure: (l, e) => l.homeErrorChange(e),
  );

  /// Step the grabbed tile one cell (or past a bigger tile).
  Future<void> nudgeGrabbed(HomeDirection direction) async {
    final id = state.grabbed;
    if (id == null) return;
    final continues = _grabMoved;
    _grabMoved = true;
    await edit(
      HomeEdit.nudge(tileId: id, direction: direction),
      continues: continues,
    );
  }

  /// Put a dragged tile's top-left cell at a cell.
  Future<void> moveTo(String id, int col, int row, {required bool continues}) =>
      edit(
        HomeEdit.move(tileId: id, col: col, row: row),
        continues: continues,
      );

  /// Step a tile to its next size.
  Future<void> resize(HomeTile tile) async {
    final next = tile.nextSize;
    if (next != null) {
      await edit(HomeEdit.resize(tileId: tile.id, size: next));
    }
  }

  Future<void> remove(String id) {
    if (state.grabbed == id) drop();
    return edit(HomeEdit.remove(tileId: id));
  }

  Future<void> add(HomeTileRef tile, {HomeCell? near}) =>
      edit(HomeEdit.add(tile: tile, near: near));

  Future<void> undo() =>
      _run((b, c) => b.homeUndo(c), failure: (l, e) => l.homeErrorUndo(e));

  Future<void> setZoom(int zoom) => _run(
    (b, c) => b.homeSetZoom(c, zoom),
    failure: (l, e) => l.homeErrorZoom(e),
  );

  Future<void> setScrollMode(HomeScrollMode mode) => _run(
    (b, c) => b.homeSetScrollMode(c, mode),
    failure: (l, e) => l.homeErrorScrolling(e),
  );

  Future<void> reset() =>
      _run((b, c) => b.homeReset(c), failure: (l, e) => l.homeErrorReset(e));
}

final homeControllerProvider = NotifierProvider<HomeController, HomeState>(
  HomeController.new,
);
