/// RommDeck's UI sound events (design 07 §7.2), in the theme tokens' order.
/// The active theme maps each to a file (`ThemeTokens.sounds`); RommDeck's
/// own are `assets/sounds/<event>.wav`, made by `tool/sounds/make_sounds.py`.
enum UiSound {
  /// Focus moved (the d-pad, a stick or the arrow keys).
  navigate('navigate'),

  /// Confirm on an item, or a menu or panel opening.
  select('select'),

  /// Back: a page, panel or dialog closes.
  back('back'),

  /// Another tab (LB/RB or the tab bar).
  tab('tab'),

  /// A folder opens: a platform, collection or smart folder.
  folderOpen('folder_open'),

  /// Back out of a folder.
  folderClose('folder_close'),

  /// A game starts.
  launch('launch'),

  /// An error notice.
  error('error'),

  /// Any other notice.
  notification('notification'),

  /// Screen swap (multiple displays, Milestone 3).
  swap('swap'),

  /// A download finished.
  downloadDone('download_done'),

  /// A sync finished with everything synced.
  syncDone('sync_done'),

  /// A save conflict waits for the user.
  conflict('conflict'),

  /// Edit mode picks something up: a Home tile, a download in the queue.
  editPickup('edit_pickup'),

  /// Edit mode puts it down.
  editPlace('edit_place'),

  /// A switch, chip or segmented choice changes.
  toggle('toggle');

  const UiSound(this.event);

  /// The event name themes use.
  final String event;

  static final Map<String, UiSound> _byEvent = {
    for (final s in UiSound.values) s.event: s,
  };

  static UiSound? byEvent(String event) => _byEvent[event];
}
