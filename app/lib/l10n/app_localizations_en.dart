// ignore_for_file: deprecated_member_use

// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get languageName => 'English';

  @override
  String get appTitle => 'RommDeck';

  @override
  String formatFileSize(String size, String unit) {
    String _temp0 = intl.Intl.selectLogic(unit, {
      'b': 'B',
      'kb': 'KB',
      'mb': 'MB',
      'gb': 'GB',
      'other': 'TB',
    });
    return '$size $_temp0';
  }

  @override
  String formatTransferRate(String size) {
    return '$size/s';
  }

  @override
  String get formatTimeLeftUnderMinute => 'Less than a minute';

  @override
  String formatMinutes(String minutes) {
    return '$minutes min';
  }

  @override
  String formatHours(String hours) {
    return '$hours h';
  }

  @override
  String formatHoursMinutes(String hours, String minutes) {
    return '$hours h $minutes min';
  }

  @override
  String get formatUnknown => 'Unknown';

  @override
  String get formatNotPlayedYet => 'Not played yet';

  @override
  String get formatNever => 'Never';

  @override
  String get formatToday => 'Today';

  @override
  String get formatYesterday => 'Yesterday';

  @override
  String formatDaysAgo(int days) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days days ago',
      one: '1 day ago',
    );
    return '$_temp0';
  }

  @override
  String get formatNeverInSentence => 'never';

  @override
  String get formatTodayInSentence => 'today';

  @override
  String get formatYesterdayInSentence => 'yesterday';

  @override
  String formatOnDate(String date) {
    return 'on $date';
  }

  @override
  String get formatDatePattern => 'd MMM y';

  @override
  String get formatTimePattern => 'HH:mm';

  @override
  String formatDateAndTime(String date, String time) {
    return '$date, $time';
  }

  @override
  String get noticeSaveUploaded => 'Save synced to RomM';

  @override
  String get noticeSaveDownloaded => 'Loaded the latest save from RomM';

  @override
  String get noticeSavedOffline =>
      'Saved on this device; it will sync when RomM is reachable';

  @override
  String get noticeSignInRefused =>
      'RomM did not accept this device\'s sign-in. Reconnect to RomM in Settings.';

  @override
  String noticeSavesUnreadable(String reason) {
    return 'RommDeck can\'t read this game\'s saves ($reason)';
  }

  @override
  String noticeDownloadFailed(String game, String reason) {
    return '$game could not be downloaded: $reason';
  }

  @override
  String noticeDownloadedNeedsEmulator(String platform) {
    return 'Downloaded. Install an emulator for $platform to play it.';
  }

  @override
  String get noticeDownloadedFilesMissing =>
      'The game\'s files are not on this device.';

  @override
  String noticeSessionSaveFailed(String detail) {
    return 'The save of the last session could not be processed: $detail';
  }

  @override
  String noticeRemovalsHeld(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count games are no longer listed by RomM. RommDeck keeps them until you confirm.',
      one: '1 game is no longer listed by RomM. RommDeck keeps it until you confirm.',
    );
    return '$_temp0';
  }

  @override
  String get noticeKeystoreUnavailable =>
      'RommDeck could not save your sign-in in the system keystore; you will need to pair again after restarting';

  @override
  String get noticeConflictKeptMine =>
      'Kept this device\'s save; the other is in the save history';

  @override
  String get noticeConflictUsedTheirs =>
      'Using the save from the other device; yours is in the save history';

  @override
  String get noticeConflictKeptBoth =>
      'Kept both: your save is now a separate playthrough';

  @override
  String get noticeConflictPlayedWithoutSync => 'Playing without syncing';

  @override
  String noticeSyncFinished(int games) {
    String _temp0 = intl.Intl.pluralLogic(
      games,
      locale: localeName,
      other: 'Synced $games games',
      one: 'Synced 1 game',
      zero: 'Everything is in sync',
    );
    return '$_temp0';
  }

  @override
  String get launchErrorAlreadyRunning => 'This game is already running';

  @override
  String get launchErrorPrivateInstall =>
      'Emulators can\'t open this copy: an earlier RommDeck build saved it in RommDeck\'s private storage. Uninstall it on this page, then download it again.';

  @override
  String launchErrorWrongInstall(String emulator) {
    return '$emulator is installed in a way that can\'t be started on this system';
  }

  @override
  String launchErrorNeedsExtraction(String player) {
    return '$player can\'t open archives. Delete the game from this device, then download it again so RommDeck unpacks it.';
  }

  @override
  String launchErrorNeedsPlaylist(String player) {
    return '$player starts multi-disc games from an .m3u playlist, and this game has none';
  }

  @override
  String launchErrorSetup(String detail) {
    return 'The emulator isn\'t set up to start this game ($detail)';
  }

  @override
  String launchErrorPrepare(String detail) {
    return 'Could not prepare the launch ($detail)';
  }

  @override
  String launchErrorStartFailed(String detail) {
    return 'The emulator did not start ($detail)';
  }

  @override
  String launchErrorConflictNotResolved(String detail) {
    return 'The save conflict was not resolved, so the game did not start ($detail)';
  }

  @override
  String get downloadFailureOffline => 'RomM can\'t be reached';

  @override
  String downloadFailureServer(String detail) {
    return 'RomM answered with an error ($detail)';
  }

  @override
  String get downloadFailureNotOnServer => 'The file is no longer on RomM';

  @override
  String get downloadFailureSignInRefused =>
      'RomM did not accept the sign-in; reconnect, then retry';

  @override
  String get downloadFailureDiskFull => 'The library folder\'s drive is full';

  @override
  String downloadFailureNotEnoughSpace(String needed, String available) {
    return 'Not enough free space: $needed needed, $available free';
  }

  @override
  String downloadFailureWriteFailed(String detail) {
    return 'A file could not be written ($detail)';
  }

  @override
  String downloadFailureChecksum(String detail) {
    return '$detail. It failed verification twice; the server\'s checksum may be out of date (rescan the game in RomM), then retry';
  }

  @override
  String downloadFailureExtractFailed(String detail) {
    return 'The game could not be unpacked ($detail)';
  }

  @override
  String downloadFailureChangedOnServer(String file) {
    return '$file changed on the server; refresh the library and try again';
  }

  @override
  String downloadFailureInterrupted(String detail) {
    return 'The transfer was cut short ($detail)';
  }

  @override
  String get downloadFailureUnknown => 'The download failed';

  @override
  String get downloadStateQueued => 'Waiting';

  @override
  String get downloadStateDownloading => 'Downloading';

  @override
  String get downloadStatePaused => 'Paused';

  @override
  String get downloadStateVerifying => 'Checking files';

  @override
  String get downloadStateExtracting => 'Unpacking';

  @override
  String get downloadStateFailed => 'Failed';

  @override
  String toastGameReady(String game) {
    return '$game is ready to play';
  }

  @override
  String toastSaveConflict(String game) {
    return 'Save conflict in $game';
  }

  @override
  String get a11yOptionsAction => 'Options';

  @override
  String get tabHome => 'Home';

  @override
  String get tabLibrary => 'Library';

  @override
  String get tabDownloads => 'Downloads';

  @override
  String get tabSettings => 'Settings';

  @override
  String get hintBack => 'Back';

  @override
  String get hintClose => 'Close';

  @override
  String get hintCancel => 'Cancel';

  @override
  String get hintOptions => 'Options';

  @override
  String get hintQuickMenu => 'Quick menu';

  @override
  String get hintSearch => 'Search';

  @override
  String get hintSelect => 'Select';

  @override
  String onboardingStepOf(int step, int count) {
    return 'Step $step of $count';
  }

  @override
  String get installInstalled => 'Installed';

  @override
  String installDownloading(int percent) {
    return 'Downloading $percent%';
  }

  @override
  String get installPaused => 'Paused';

  @override
  String get installQueued => 'Queued';

  @override
  String get installFailed => 'Download failed';

  @override
  String get installMissing => 'Files missing';

  @override
  String get installOrphaned => 'Removed from RomM';

  @override
  String get installNotInstalled => 'On RomM';

  @override
  String get saveStatusSynced => 'Save synced';

  @override
  String get saveStatusPending => 'Sync waiting';

  @override
  String get saveStatusConflict => 'Save conflict';

  @override
  String get saveStatusOffline => 'Offline';

  @override
  String get saveStatusNone => 'No save';

  @override
  String a11yJoin(String first, String second) {
    return '$first, $second';
  }

  @override
  String get a11yInstalled => 'installed';

  @override
  String a11yDownloading(int percent) {
    return 'downloading, $percent percent';
  }

  @override
  String a11yPaused(int percent) {
    return 'download paused at $percent percent';
  }

  @override
  String get a11yQueued => 'waiting to download';

  @override
  String get a11yDownloadFailed => 'download failed';

  @override
  String get a11yFilesMissing => 'files missing';

  @override
  String get a11yRemovedFromRomm => 'removed from RomM';

  @override
  String get a11yNotDownloaded => 'not downloaded';

  @override
  String get a11yFavourite => 'favourite';

  @override
  String get a11ySaveConflict => 'save conflict';

  @override
  String get a11ySaveWaiting => 'save waiting to sync';

  @override
  String get hintOpen => 'Open';

  @override
  String get hintTurnOn => 'Turn on';

  @override
  String get hintTurnOff => 'Turn off';

  @override
  String get hintChoose => 'Choose';

  @override
  String get hintType => 'Type';

  @override
  String get commonCancel => 'Cancel';

  @override
  String get commonOk => 'OK';

  @override
  String get commonTryAgain => 'Try again';

  @override
  String get errorSomethingWentWrong => 'Something went wrong';

  @override
  String panelClose(String panel) {
    return 'Close $panel';
  }

  @override
  String get nowPlayingTitle => 'NOW PLAYING';

  @override
  String get nowPlayingYourGame => 'Your game';

  @override
  String nowPlayingElapsed(String time) {
    return 'Playing for $time';
  }

  @override
  String get nowPlayingSyncNote =>
      'RommDeck syncs your save to RomM when you quit the game.';

  @override
  String get nowPlayingHide => 'Hide';

  @override
  String get signOutTitle => 'Sign out of RomM?';

  @override
  String get signOutMessage =>
      'Downloaded games and saves stay on this device. You can pair again at any time.';

  @override
  String get signOutConfirm => 'Sign out';

  @override
  String errorCouldNotSignOut(String error) {
    return 'Could not sign out: $error';
  }

  @override
  String get notificationsTitle => 'Notifications';

  @override
  String get notificationsEmpty => 'Nothing new';

  @override
  String get notificationsClearAll => 'Clear all';

  @override
  String get menuSettings => 'Settings';

  @override
  String get menuDownloads => 'Downloads';

  @override
  String get menuSyncCenter => 'Sync center';

  @override
  String get menuSearch => 'Search';

  @override
  String get menuHelp => 'Help and about';

  @override
  String get menuSignOut => 'Sign out';

  @override
  String get menuQuit => 'Quit RommDeck';

  @override
  String menuSignedIn(String user) {
    return 'Signed in as $user';
  }

  @override
  String menuSignedInDemo(String user) {
    return 'Signed in as $user (demo library)';
  }

  @override
  String get helpConfirm => 'Open, confirm';

  @override
  String get helpBack => 'Back, close';

  @override
  String get helpOptions => 'Options for the focused item';

  @override
  String get helpSearch => 'Search';

  @override
  String get helpTabPrev => 'Previous tab';

  @override
  String get helpTabNext => 'Next tab';

  @override
  String get helpPanelLeft => 'Activity: downloads and sync';

  @override
  String get helpPanelRight => 'Quick settings';

  @override
  String get helpStart => 'This menu';

  @override
  String get helpSelect => 'Menu for the current page';

  @override
  String get helpLetterPrev => 'Previous letter in long lists';

  @override
  String get helpLetterNext => 'Next letter in long lists';

  @override
  String get helpYourController => 'Your controller';

  @override
  String get helpNoController => 'No controller connected: showing Xbox names';

  @override
  String get helpControls => 'Controls';

  @override
  String get helpAbout => 'About';

  @override
  String helpVersion(String version) {
    return 'RommDeck $version';
  }

  @override
  String get helpLicence =>
      'Free software under the GPL-3.0. Your library lives on your RomM server.';

  @override
  String get quickSettingsTitle => 'Quick settings';

  @override
  String get quickSettingsAll => 'All appearance settings';

  @override
  String get settingsLightOrDark => 'Light or dark';

  @override
  String get settingsLook => 'Look';

  @override
  String get settingsReduceMotion => 'Reduce motion';

  @override
  String get settingsPerformanceMode => 'Performance mode';

  @override
  String get optionSystem => 'System';

  @override
  String get optionOn => 'On';

  @override
  String get optionOff => 'Off';

  @override
  String get optionAuto => 'Auto';

  @override
  String get hintUse => 'Use';

  @override
  String get freeSpaceTitle => 'Free up space';

  @override
  String get activityTitle => 'Activity';

  @override
  String get statusMenu => 'Menu';

  @override
  String get syncStateSynced => 'Synced';

  @override
  String get syncStateSyncing => 'Syncing';

  @override
  String get syncStateWaiting => 'Waiting to upload';

  @override
  String get syncStateOffline => 'Offline';

  @override
  String get syncStateConflict => 'Conflict';

  @override
  String statusSync(String state) {
    return 'Sync: $state';
  }

  @override
  String statusSyncCount(String state, int count) {
    return 'Sync: $state, $count';
  }

  @override
  String statusDownloading(int count, int percent) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count downloading, $percent percent',
      one: '1 downloading, $percent percent',
    );
    return '$_temp0';
  }

  @override
  String statusNotificationsUnread(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Notifications, $count new',
      one: 'Notifications, 1 new',
    );
    return '$_temp0';
  }

  @override
  String get networkWifi => 'Wi-Fi';

  @override
  String get networkWired => 'Wired network';

  @override
  String get networkMobile => 'Mobile data';

  @override
  String get networkNone => 'No network';

  @override
  String get networkOther => 'Connected';

  @override
  String get networkUnknown => 'Network unknown';

  @override
  String batteryLevel(int percent) {
    return 'Battery $percent%';
  }

  @override
  String batteryCharging(int percent) {
    return 'Battery $percent%, charging';
  }

  @override
  String batteryPercent(int percent) {
    return '$percent%';
  }

  @override
  String get activityNothingDownloading => 'Nothing downloading';

  @override
  String activityAllDownloads(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'All $count downloads',
      one: 'All 1 download',
    );
    return '$_temp0';
  }

  @override
  String get activityOpenDownloads => 'Open Downloads';

  @override
  String get activitySync => 'Sync';

  @override
  String get activityOpenSyncCenter => 'Open Sync center';

  @override
  String syncUnavailable(String error) {
    return 'Sync status unavailable: $error';
  }

  @override
  String get syncChecking => 'Checking sync…';

  @override
  String get syncConflicts => 'Conflicts';

  @override
  String get syncWaitingTitle => 'Waiting to sync';

  @override
  String get syncNothingWaiting => 'Nothing waiting';

  @override
  String get syncLastSynced => 'Last synced';

  @override
  String get syncNoneYet => 'No saves synced yet';

  @override
  String get syncHeadlineSynced => 'Everything is in sync';

  @override
  String get syncHeadlineSyncing => 'Syncing…';

  @override
  String syncHeadlineWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count games wait to sync',
      one: '1 game waits to sync',
    );
    return '$_temp0';
  }

  @override
  String syncHeadlineOfflineWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Offline: $count games wait for the server',
      one: 'Offline: 1 game waits for the server',
    );
    return '$_temp0';
  }

  @override
  String syncHeadlineConflicts(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count save conflicts need you',
      one: '1 save conflict needs you',
    );
    return '$_temp0';
  }

  @override
  String syncLastSync(String when) {
    return 'Last sync: $when';
  }

  @override
  String get syncNow => 'Sync now';

  @override
  String errorCouldNotSync(String error) {
    return 'Could not sync: $error';
  }

  @override
  String get syncAnotherDevice => 'another device';

  @override
  String syncConflictSubtitle(String device) {
    return 'Saves differ between this device and $device';
  }

  @override
  String get syncResolve => 'Resolve';

  @override
  String errorCouldNotResolveConflict(String error) {
    return 'Could not resolve the conflict: $error';
  }

  @override
  String get syncWaitOffline => 'Waiting for the server';

  @override
  String get syncWaitRetry => 'Will try again';

  @override
  String syncWaitRetryDetail(String detail) {
    return 'Will try again: $detail';
  }

  @override
  String get syncWaitReconnect => 'Sign in again in Settings';

  @override
  String get syncWaitUnreadable => 'Cannot read the save folder';

  @override
  String syncWaitUnreadableDetail(String detail) {
    return 'Cannot read the save folder: $detail';
  }

  @override
  String syncWaitingSince(String reason, String when) {
    return '$reason · since $when';
  }

  @override
  String downloadProgress(int percent, String received, String total) {
    return '$percent% · $received of $total';
  }

  @override
  String get hintResume => 'Resume';

  @override
  String get hintPause => 'Pause';

  @override
  String downloadResumeGame(String game) {
    return 'Resume $game';
  }

  @override
  String downloadPauseGame(String game) {
    return 'Pause $game';
  }

  @override
  String errorCouldNotStart(String game, String error) {
    return 'Could not start $game: $error';
  }

  @override
  String needsDownloadTitle(String game) {
    return 'Download $game?';
  }

  @override
  String needsDownloadMessage(String game) {
    return '$game is not on this device yet. RommDeck can download it from RomM and start it when it is ready.';
  }

  @override
  String needsEmulatorTitle(String platform) {
    return 'No player for $platform';
  }

  @override
  String needsEmulatorMessage(String platform) {
    return 'RommDeck starts games in an emulator installed on this device, and none of the ones it knows can run $platform games here yet. Install one (RetroArch covers most systems), then open Settings → Emulators and choose Rescan. If it is already installed somewhere RommDeck did not look, choose Locate there instead.';
  }

  @override
  String get needsEmulatorOpenSettings => 'Open Settings';

  @override
  String toastDownloadingThenPlay(String game) {
    return 'Downloading $game. It starts when ready.';
  }

  @override
  String toastDownloading(String game) {
    return 'Downloading $game';
  }

  @override
  String errorCouldNotDownload(String game, String error) {
    return 'Could not download $game: $error';
  }

  @override
  String errorCouldNotUpdateFavourites(String error) {
    return 'Could not update favourites: $error';
  }

  @override
  String errorCouldNotPause(String error) {
    return 'Could not pause: $error';
  }

  @override
  String errorCouldNotResume(String error) {
    return 'Could not resume: $error';
  }

  @override
  String errorCouldNotCancel(String error) {
    return 'Could not cancel: $error';
  }

  @override
  String errorCouldNotDelete(String game, String error) {
    return 'Could not delete $game: $error';
  }

  @override
  String uninstallTitle(String game) {
    return 'Delete $game from this device?';
  }

  @override
  String get uninstallMessage =>
      'The game stays in your RomM library and can be downloaded again. Saves are kept.';

  @override
  String get uninstallConfirm => 'Delete';

  @override
  String get gamePlay => 'Play';

  @override
  String get gameDownloadAndPlay => 'Download and play';

  @override
  String get gamePauseDownload => 'Pause download';

  @override
  String get gameResumeDownload => 'Resume download';

  @override
  String get gameCancelDownload => 'Cancel download';

  @override
  String get gameDownloadOnly => 'Download only';

  @override
  String get gameRemoveFavourite => 'Remove from favourites';

  @override
  String get gameAddFavourite => 'Add to favourites';

  @override
  String get gameDetails => 'Details';

  @override
  String get gameDeleteFromDevice => 'Delete from this device';

  @override
  String get conflictOnThisDevice => 'On this device';

  @override
  String get conflictThisDevice => 'This device';

  @override
  String get conflictKeepMine => 'Keep mine';

  @override
  String get conflictOnRomm => 'On RomM';

  @override
  String get conflictAnotherDevice => 'Another device';

  @override
  String get conflictUseTheirs => 'Use theirs';

  @override
  String get conflictTitle => 'Save conflict';

  @override
  String conflictMessage(String game, String slot) {
    return '$game ($slot) changed here and on another device since the last sync. Choose which save to continue from. The other one stays in the save history.';
  }

  @override
  String get conflictKeepBoth => 'Keep both';

  @override
  String get conflictPlayWithoutSync => 'Play without syncing';

  @override
  String get conflictSaved => 'Saved';

  @override
  String get conflictPlayed => 'Played';

  @override
  String libraryPlayedFor(String duration) {
    return 'Played $duration';
  }

  @override
  String get formatMonthPattern => 'MMM y';

  @override
  String get layoutGrid => 'Grid';

  @override
  String get layoutCarousel => 'Carousel';

  @override
  String get layoutRows => 'Rows';

  @override
  String get layoutList => 'List';

  @override
  String get layoutShowcase => 'Showcase';

  @override
  String errorCouldNotRememberLayout(String error) {
    return 'Could not remember the layout: $error';
  }

  @override
  String get sortName => 'Name';

  @override
  String get sortLastPlayed => 'Last played';

  @override
  String get sortRecentlyAdded => 'Recently added';

  @override
  String get sortReleaseDate => 'Release date';

  @override
  String get sortAToZ => 'A to Z';

  @override
  String get sortZToA => 'Z to A';

  @override
  String get sortMostRecentFirst => 'Most recent first';

  @override
  String get sortLeastRecentFirst => 'Least recent first';

  @override
  String get sortNewestFirst => 'Newest first';

  @override
  String get sortOldestFirst => 'Oldest first';

  @override
  String get rowContinuePlaying => 'Continue playing';

  @override
  String get rowInstalled => 'Installed';

  @override
  String get rowRecentlyAdded => 'Recently added';

  @override
  String get rowAllGames => 'All games';

  @override
  String libraryGamesInstalled(String games, int installed) {
    return '$games · $installed installed';
  }

  @override
  String get libraryCollection => 'Collection';

  @override
  String get libraryFolders => 'Folders';

  @override
  String get libraryPlatforms => 'Platforms';

  @override
  String libraryInstalledCount(int count) {
    return '$count installed';
  }

  @override
  String libraryOnThisDevice(int count) {
    return '$count on this device';
  }

  @override
  String get libraryPlayedLately => 'Played lately';

  @override
  String get libraryInThisFolder => 'In this folder';

  @override
  String libraryPlayedWhen(String when) {
    return 'played $when';
  }

  @override
  String libraryPlatformAndState(String platform, String state) {
    return '$platform · $state';
  }

  @override
  String librarySyncedWhen(String when) {
    return 'Synced $when';
  }

  @override
  String get gameFavourite => 'Favourite';

  @override
  String get smartFavourites => 'Favourites';

  @override
  String get smartNeverPlayed => 'Never played';

  @override
  String get widgetRecentlyPlayed => 'Recently played';

  @override
  String get widgetSyncStatus => 'Sync status';

  @override
  String get widgetClock => 'Clock';

  @override
  String get widgetRommStats => 'RomM stats';

  @override
  String get homeFolder => 'Folder';

  @override
  String get homeTile => 'Tile';

  @override
  String gamesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count games',
      one: '1 game',
    );
    return '$_temp0';
  }

  @override
  String get homeEditPutDown => 'Put down';

  @override
  String get homeEditMove => 'Move';

  @override
  String widgetPlatformsCollections(int platforms, int collections) {
    String _temp0 = intl.Intl.pluralLogic(
      platforms,
      locale: localeName,
      other: '$platforms platforms',
      one: '1 platform',
    );
    String _temp1 = intl.Intl.pluralLogic(
      collections,
      locale: localeName,
      other: '$collections collections',
      one: '1 collection',
    );
    return '$_temp0 · $_temp1';
  }

  @override
  String get widgetPickSomething => 'Pick something to play';

  @override
  String get widgetGamesShowUpHere => 'Games you play show up here.';

  @override
  String get widgetNothingPlayed => 'Nothing played yet';

  @override
  String widgetSaveConflicts(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count save conflicts',
      one: '1 save conflict',
    );
    return '$_temp0';
  }

  @override
  String widgetWaitingToSync(int count) {
    return '$count waiting to sync';
  }

  @override
  String get widgetSavesSynced => 'Saves synced';

  @override
  String get widgetRomm => 'RomM';

  @override
  String widgetRommVersion(String version) {
    return 'RomM $version';
  }

  @override
  String widgetPlatformWhen(String platform, String when) {
    return '$platform · $when';
  }

  @override
  String widgetDownloadsCount(int count) {
    return 'Downloads · $count';
  }

  @override
  String homeErrorChange(String error) {
    return 'Could not change Home: $error';
  }

  @override
  String homeErrorUndo(String error) {
    return 'Could not undo: $error';
  }

  @override
  String homeErrorZoom(String error) {
    return 'Could not zoom: $error';
  }

  @override
  String homeErrorScrolling(String error) {
    return 'Could not change scrolling: $error';
  }

  @override
  String homeErrorReset(String error) {
    return 'Could not reset Home: $error';
  }

  @override
  String homeSize(int width, int height) {
    return '$width×$height';
  }

  @override
  String get homeEditDone => 'Done';

  @override
  String get homeEditAddTile => 'Add tile';

  @override
  String get homeEditUndo => 'Undo';

  @override
  String get homeEditMoreRows => 'More rows';

  @override
  String get homeEditFewerRows => 'Fewer rows';

  @override
  String get homeEditPagesOn => 'Pages: on';

  @override
  String get homeEditPagesOff => 'Pages: off';

  @override
  String get homeEditReset => 'Reset';

  @override
  String get homeResetTitle => 'Reset Home?';

  @override
  String get homeResetMessage =>
      'Home goes back to how it started, built from your library as it is now. You can undo this.';

  @override
  String homeRows(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count rows',
      one: '1 row',
    );
    return '$_temp0';
  }

  @override
  String get homeEditHome => 'Edit Home';

  @override
  String get homeRemoveTile => 'Remove from Home';

  @override
  String homeMakeSize(String size) {
    return 'Make it $size';
  }

  @override
  String get homeAddTileHere => 'Add a tile here';

  @override
  String get homeDoneEditing => 'Done editing';

  @override
  String homeOnHome(String tile) {
    return '$tile (on Home)';
  }

  @override
  String get homeAddTitle => 'Add to Home';

  @override
  String get homeSearchGames => 'Search games';

  @override
  String homeErrorListTiles(String error) {
    return 'Could not list tiles: $error';
  }

  @override
  String get homeAddGames => 'Games';

  @override
  String get homeAddWidgets => 'Widgets';

  @override
  String get homeAddSmartFolders => 'Smart folders';

  @override
  String get homeAddCollections => 'Collections';

  @override
  String get homeAddATile => 'Add a tile';

  @override
  String get homeZoom => 'Zoom';

  @override
  String get homeFewerLargerRows => 'Fewer, larger rows';

  @override
  String get homeMoreSmallerRows => 'More, smaller rows';

  @override
  String get homePageMode => 'Page Mode';

  @override
  String get homeEmpty => 'Home is empty';

  @override
  String get homeAddTiles => 'Add tiles';

  @override
  String homeSyncProgress(int done, int total) {
    return '$done / $total';
  }

  @override
  String get menuLayout => 'Layout';

  @override
  String get libraryRefresh => 'Refresh from RomM';

  @override
  String get libraryEmptyTitle => 'Your library is empty';

  @override
  String get libraryEmptyMessage =>
      'Games appear here once RomM has them and the first sync has finished.';

  @override
  String libraryHeaderCounts(String games, int platforms, int installed) {
    String _temp0 = intl.Intl.pluralLogic(
      platforms,
      locale: localeName,
      other: '$platforms platforms',
      one: '1 platform',
    );
    return '$games on $_temp0 · $installed on this device';
  }

  @override
  String get libraryView => 'View';

  @override
  String get menuSort => 'Sort';

  @override
  String get menuSortBy => 'Sort by';

  @override
  String get menuOrder => 'Order';

  @override
  String get menuFilter => 'Filter';

  @override
  String get filterInstalledOnly => 'Installed only';

  @override
  String get filterFavouritesOnly => 'Favourites only';

  @override
  String get filterPlayed => 'Played';

  @override
  String get filterAll => 'All';

  @override
  String get menuLargerCovers => 'Larger covers';

  @override
  String get menuSmallerCovers => 'Smaller covers';

  @override
  String get menuSpinDisc => 'Spin the disc';

  @override
  String get gamesEmptyTitle => 'No games here';

  @override
  String get gamesEmptyFiltered => 'Try turning off a filter in Sort & view.';

  @override
  String get commonLoading => 'Loading…';

  @override
  String gamesSortSummary(String sort, String direction) {
    return '$sort, $direction';
  }

  @override
  String get gamesFilterInstalledOnly => 'installed only';

  @override
  String get gamesFilterFavouritesOnly => 'favourites only';

  @override
  String get gamesFilterPlayed => 'played';

  @override
  String get gamesFilterNeverPlayed => 'never played';

  @override
  String get gamesSortAndView => 'Sort & view';

  @override
  String get gamesNextPlatform => 'Next platform';

  @override
  String get gamesPreviousPlatform => 'Previous platform';

  @override
  String get gameTabInfo => 'Info';

  @override
  String get gameTabSaves => 'Saves';

  @override
  String get gameTabActivity => 'Activity';

  @override
  String get gameTabMedia => 'Media';

  @override
  String a11yTabAlerts(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count need attention',
      one: '1 needs attention',
    );
    return '$_temp0';
  }

  @override
  String get hintShow => 'Show';

  @override
  String get hintTabs => 'Tabs';

  @override
  String get gameOtherVersions => 'Other versions';

  @override
  String get gameOtherVersionsMessage =>
      'The same game in another region or revision on RomM.';

  @override
  String get gameSaveHistory => 'Save history';

  @override
  String get gamePlayActivity => 'Play activity';

  @override
  String get gameOtherVersionsMenu => 'Other versions…';

  @override
  String get gameMenuShow => 'Show';

  @override
  String get gameMenuTab => 'Tab';

  @override
  String get gameMenuGame => 'Game';

  @override
  String get gameMoreOptions => 'More options';

  @override
  String get formatDayMonthPattern => 'd MMM';

  @override
  String get saveSlotMain => 'Main save';

  @override
  String get saveSlotHardcore => 'Hardcore save';

  @override
  String get saveOriginPlayedHere => 'Played here';

  @override
  String get saveOriginDownloaded => 'From RomM';

  @override
  String get saveOriginFoundOnDisk => 'Found on disk';

  @override
  String get saveOriginRestored => 'Restored';

  @override
  String get saveOriginImported => 'Imported';

  @override
  String get saveKeepPinned => 'Pinned: always kept';

  @override
  String get saveKeepUnsynced => 'Kept until it is on RomM';

  @override
  String get saveKeepConflict => 'Kept while the conflict is open';

  @override
  String saveKeepMayBeRemoved(int count) {
    return 'Older than the newest $count: removed at the next sync unless pinned';
  }

  @override
  String get restoreBlockedRunning => 'Quit the game first: it is running.';

  @override
  String get restoreBlockedNoSaveFolder =>
      'RommDeck does not know where this game\'s emulator keeps saves.';

  @override
  String restoreBlockedUnreadable(String reason) {
    return 'RommDeck cannot read the save folder ($reason).';
  }

  @override
  String restoreBlockedOtherEmulator(
    String versionEmulator,
    String currentEmulator,
  ) {
    return 'This save is from $versionEmulator; the game now plays in $currentEmulator, which cannot read it.';
  }

  @override
  String get restoreBlockedConflictOpen =>
      'A save conflict waits on this game. Answer it first.';

  @override
  String get saveDeviceRomm => 'RomM';

  @override
  String get saveDeviceUnknown => 'Unknown device';

  @override
  String gamePlayedHere(String duration) {
    return '$duration here';
  }

  @override
  String get gameNotPlayedHere => 'Not played here';

  @override
  String gamePlayedAllDevices(String duration) {
    return '$duration on all devices';
  }

  @override
  String get infoListSeparator => ', ';

  @override
  String get infoGenres => 'Genres';

  @override
  String infoDevelopers(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Developers',
      one: 'Developer',
    );
    return '$_temp0';
  }

  @override
  String infoPublishers(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Publishers',
      one: 'Publisher',
    );
    return '$_temp0';
  }

  @override
  String get infoCompanies => 'Companies';

  @override
  String get infoReleased => 'Released';

  @override
  String get infoRegions => 'Regions';

  @override
  String get infoLanguages => 'Languages';

  @override
  String get infoPlayers => 'Players';

  @override
  String get infoRating => 'Rating';

  @override
  String infoRatingValue(int rating) {
    return '$rating / 100';
  }

  @override
  String get infoFile => 'File';

  @override
  String get infoSize => 'Size';

  @override
  String infoSizeValue(String size, int files) {
    String _temp0 = intl.Intl.pluralLogic(
      files,
      locale: localeName,
      other: '$files files',
      one: '1 file',
    );
    return '$size in $_temp0';
  }

  @override
  String get infoEmulator => 'Emulator';

  @override
  String infoEmulatorNotInstalled(String emulator) {
    return '$emulator (not installed)';
  }

  @override
  String get infoLastPlayed => 'Last played';

  @override
  String infoAboutGame(String game) {
    return 'About $game';
  }

  @override
  String get infoAbout => 'About';

  @override
  String get infoNoDescription => 'No description on RomM yet.';

  @override
  String get infoOtherVersions => 'Other versions on RomM';

  @override
  String get mediaScreenshots => 'Screenshots';

  @override
  String get mediaEmptyTitle => 'No media on RomM yet';

  @override
  String get mediaEmptyMessage =>
      'Screenshots and trailers appear here when RomM\'s metadata has them. The manual viewer comes in a later version.';

  @override
  String mediaScreenshot(int number) {
    return 'Screenshot $number';
  }

  @override
  String get hintView => 'View';

  @override
  String mediaScreenshotOf(int number, int count) {
    return 'Screenshot $number of $count';
  }

  @override
  String get commonPrevious => 'Previous';

  @override
  String get commonNext => 'Next';

  @override
  String get mediaTrailer => 'Trailer';

  @override
  String get mediaWatch => 'Watch';

  @override
  String mediaWatchTrailerOf(String game) {
    return 'Watch the trailer of $game';
  }

  @override
  String get mediaLinkCopiedNoBrowser => 'Link copied: no browser answered';

  @override
  String get mediaCopyLink => 'Copy the link';

  @override
  String get mediaLinkCopied => 'Link copied';

  @override
  String get savesErrorTitle => 'Could not read the save history';

  @override
  String get savesFolderNoSupport =>
      'RommDeck does not know where this game\'s emulator keeps saves, so they are not synced.';

  @override
  String savesFolderUnreadable(String reason) {
    return 'RommDeck cannot read this game\'s save folder ($reason). Its saves wait until it can.';
  }

  @override
  String get savesEmptyTitle => 'No saves yet';

  @override
  String get savesEmptyMessage =>
      'Saves appear here after you play. Every version is kept on this device and synced with RomM.';

  @override
  String savesConflictNotice(String slot, String device) {
    return '$slot changed here and on $device. Choose which to keep; the other stays in the history.';
  }

  @override
  String get savesPlaying => 'Playing';

  @override
  String get savesNotSyncedYet => 'Not synced with RomM yet';

  @override
  String savesLastSynced(String when) {
    return 'Last synced $when';
  }

  @override
  String savesPlayedFor(String duration) {
    return '$duration played';
  }

  @override
  String get savesCurrent => 'Current';

  @override
  String get savesPinned => 'Pinned';

  @override
  String get savesWaiting => 'Waiting';

  @override
  String get savesOnRomm => 'On RomM';

  @override
  String savesFrom(String when) {
    return 'Save from $when';
  }

  @override
  String get savesVersionActions => 'Restore, pin, export';

  @override
  String get saveRestoreThis => 'Restore this save';

  @override
  String get saveUnpin => 'Unpin';

  @override
  String get savePin => 'Pin: always keep it';

  @override
  String get saveExport => 'Export to a file…';

  @override
  String saveRestoreTitle(String when) {
    return 'Restore the save from $when?';
  }

  @override
  String get saveRestoreMessage =>
      'It becomes the save you play. RommDeck uploads it to RomM as a new version, so your other devices get it too. The save it replaces stays in this list: nothing is deleted.';

  @override
  String get saveRestoreMessageOtherSlot =>
      'It is copied into your main save and becomes the one you play. RommDeck uploads it to RomM as a new version, so your other devices get it too. The save it replaces stays in this list: nothing is deleted.';

  @override
  String get saveRestore => 'Restore';

  @override
  String get saveRestoredSynced => 'Save restored and uploaded to RomM';

  @override
  String get saveRestoredWaiting =>
      'Save restored. It uploads to RomM when RommDeck can reach it.';

  @override
  String get saveAlreadyCurrent => 'That is already the current save';

  @override
  String get saveNotRestored => 'The save was not restored';

  @override
  String saveRestoredConflict(String device) {
    return 'Save restored here, but $device changed it too';
  }

  @override
  String errorCouldNotRestore(String error) {
    return 'Could not restore the save: $error';
  }

  @override
  String get savePinnedHereOnly =>
      'Pinned here. RomM could not pin it right now; pin it again later.';

  @override
  String get saveUnpinnedHereOnly =>
      'Unpinned here. RomM could not unpin it right now.';

  @override
  String get savePinned => 'Pinned: this save is always kept';

  @override
  String get saveUnpinned => 'Unpinned';

  @override
  String errorCouldNotPin(String error) {
    return 'Could not change the pin: $error';
  }

  @override
  String get saveExportHere => 'Export here';

  @override
  String errorCouldNotExportSave(String error) {
    return 'Could not export the save: $error';
  }

  @override
  String get errorNoSharedStorage => 'shared storage is not available';

  @override
  String saveExportedTo(String path) {
    return 'Save exported to $path';
  }

  @override
  String get saveExported => 'Save exported';

  @override
  String saveExportedMessage(String path) {
    return 'A copy of this save is in the file below. RommDeck keeps its own copy in the save history.\n\n$path';
  }

  @override
  String get activityErrorTitle => 'Could not read the play history';

  @override
  String get activityEmptyTitle => 'Not played on this device yet';

  @override
  String get activityEmptyMessage =>
      'Play sessions are recorded here, and RomM adds up the time from every device.';

  @override
  String get activityOnThisDevice => 'On this device';

  @override
  String get activityOnAllDevices => 'On all devices';

  @override
  String get activityNotKnownYet => 'Not known yet';

  @override
  String get activitySessionsHere => 'Sessions here';

  @override
  String get activityLongestSession => 'Longest session';

  @override
  String get activitySessionsTitle => 'Sessions on this device';

  @override
  String activityLatestOf(int shown, int count) {
    return 'latest $shown of $count';
  }

  @override
  String get activityThisWeek => 'This week';

  @override
  String activityWeekOf(String date) {
    return 'Week of $date';
  }

  @override
  String get activityNotPlayed => 'not played';

  @override
  String activityGraphLabel(int weeks, String total) {
    String _temp0 = intl.Intl.pluralLogic(
      weeks,
      locale: localeName,
      other: 'Play time per week, last $weeks weeks: $total in all',
      one: 'Play time per week, last week: $total in all',
    );
    return '$_temp0';
  }

  @override
  String activityLastWeeks(int weeks) {
    String _temp0 = intl.Intl.pluralLogic(
      weeks,
      locale: localeName,
      other: 'Last $weeks weeks',
      one: 'Last week',
    );
    return '$_temp0';
  }

  @override
  String get activityNoPlay => 'No play';

  @override
  String activityInAll(String duration) {
    return '$duration in all';
  }

  @override
  String activityWeekValue(String week, String value) {
    return '$week: $value';
  }

  @override
  String get activityNow => 'Now';

  @override
  String activitySessionLabel(String duration, String when) {
    return 'Played $duration on $when';
  }

  @override
  String get activityNotSentYet => 'Not sent yet';

  @override
  String get storageInternal => 'Internal storage';

  @override
  String get storageSdCard => 'SD card';

  @override
  String freeSpaceUninstallOne(String game) {
    return 'Uninstall $game?';
  }

  @override
  String freeSpaceUninstallMany(int count) {
    return 'Uninstall $count games?';
  }

  @override
  String freeSpaceUninstallMessage(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'This frees $size on this device. Saves stay in the vault and on RomM, and you can download them again at any time.',
      one:
          'This frees $size on this device. Saves stay in the vault and on RomM, and you can download it again at any time.',
    );
    return '$_temp0';
  }

  @override
  String get freeSpaceUninstall => 'Uninstall';

  @override
  String freeSpaceFreed(String size) {
    return 'Freed $size';
  }

  @override
  String freeSpaceGameFailed(String game, String error) {
    return '$game: $error';
  }

  @override
  String errorCouldNotUninstall(String error) {
    return 'Could not uninstall: $error';
  }

  @override
  String get freeSpaceIntro =>
      'Games you have not played for longest come first. Saves stay in the vault and on RomM.';

  @override
  String freeSpaceRootFree(String folder, String size) {
    return '$folder: $size free';
  }

  @override
  String get freeSpaceEmptyTitle => 'Nothing installed';

  @override
  String get freeSpaceEmptyMessage => 'Games you download appear here.';

  @override
  String freeSpaceLastPlayed(String when) {
    return 'Last played $when';
  }

  @override
  String freeSpaceNeverPlayedInstalled(String when) {
    return 'Never played · installed $when';
  }

  @override
  String get freeSpaceKeep => 'Keep';

  @override
  String get freeSpaceSelectHint =>
      'Select the games to remove from this device.';

  @override
  String freeSpaceSelected(int count, String size) {
    return '$count selected · frees $size';
  }

  @override
  String get freeSpaceSelectNone => 'Select none';

  @override
  String get freeSpaceUninstalling => 'Uninstalling…';

  @override
  String errorCouldNotMoveDownload(String error) {
    return 'Could not move the download: $error';
  }

  @override
  String get downloadsQueue => 'Queue';

  @override
  String get downloadsStorage => 'Storage';

  @override
  String get downloadsPauseAll => 'Pause all';

  @override
  String get downloadsResumeAll => 'Resume all';

  @override
  String get downloadsSpace => 'Space';

  @override
  String get downloadsEmptyMessage =>
      'Games you download from your library appear here.';

  @override
  String get downloadsBrowse => 'Browse the library';

  @override
  String get downloadsUpNext => 'Up next';

  @override
  String get downloadsReorderNote =>
      'Pick one up with its handle to change the order.';

  @override
  String get downloadsFoundInPlace => 'Found in place';

  @override
  String get downloadsFoundInPlaceNote =>
      'Games RommDeck found outside its folders';

  @override
  String get downloadsNoFolderTitle => 'No library folder yet';

  @override
  String get downloadsNoFolderMessage => 'Your first download creates one.';

  @override
  String downloadsCountDownloading(int count) {
    return '$count downloading';
  }

  @override
  String downloadsCountWaiting(int count) {
    return '$count waiting';
  }

  @override
  String downloadsCountFailed(int count) {
    return '$count failed';
  }

  @override
  String downloadsToGo(String size) {
    return '$size to go';
  }

  @override
  String downloadsOpenGame(String game) {
    return 'Open $game';
  }

  @override
  String downloadsStageProgress(String stage, String received, String total) {
    return '$stage · $received of $total';
  }

  @override
  String downloadsTimeLeft(String time) {
    return '$time left';
  }

  @override
  String downloadsCancelGame(String game) {
    return 'Cancel $game';
  }

  @override
  String downloadsPausedAt(int percent, String size) {
    return 'Paused at $percent% · $size';
  }

  @override
  String downloadsWaitingSize(String size) {
    return 'Waiting · $size';
  }

  @override
  String downloadsPlaceGame(String game) {
    return 'Place $game';
  }

  @override
  String downloadsMoveGame(String game) {
    return 'Move $game';
  }

  @override
  String get downloadsPlace => 'Place';

  @override
  String downloadsRetryGame(String game) {
    return 'Retry $game';
  }

  @override
  String downloadsRemoveGame(String game) {
    return 'Remove $game';
  }

  @override
  String downloadsUsedIn(String size, int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count games',
      one: '1 game',
    );
    return '$size in $_temp0';
  }

  @override
  String downloadsFree(String size) {
    return '$size free';
  }

  @override
  String get downloadsNoGamesHere => 'No games installed here yet.';

  @override
  String downloadsShowAll(int count) {
    return 'Show all $count';
  }

  @override
  String downloadsRootUsage(String used, String free) {
    return '$used used by games · $free free';
  }

  @override
  String downloadsPlayedWhen(String when) {
    return 'Played $when';
  }

  @override
  String get searchPlatform => 'Platform';

  @override
  String get searchAllPlatforms => 'All platforms';

  @override
  String get searchClearFilters => 'Clear filters';

  @override
  String get searchRecent => 'Recent searches';

  @override
  String get searchClearRecent => 'Clear recent searches';

  @override
  String get searchFiltersOn => 'Filters on';

  @override
  String get searchFilters => 'Filters';

  @override
  String get searchHint => 'Games, platforms, collections';

  @override
  String get searchEmptyTitle => 'Search your library';

  @override
  String get searchEmptyMessage =>
      'Type part of a name. Words match the start of words: \"sup mar\" finds Super Mario. Use \"quotes\" for a phrase and -word to leave games out.';

  @override
  String get searchFailed => 'Search failed';

  @override
  String searchNothingMatches(String text) {
    return 'Nothing matches \"$text\"';
  }

  @override
  String get searchNothingFiltered =>
      'Filters are on: try clearing them (Select).';

  @override
  String get searchNothingHint => 'Check the spelling, or try fewer words.';

  @override
  String searchNoGamesFiltered(String text) {
    return 'No games match \"$text\" with these filters (Select changes them).';
  }

  @override
  String searchNoGames(String text) {
    return 'No games match \"$text\".';
  }

  @override
  String get oskClose => 'Close keyboard';

  @override
  String get oskDelete => 'Delete';

  @override
  String get oskSpace => 'Space';

  @override
  String get oskShift => 'Shift';

  @override
  String get oskCapsLock => 'Caps lock';

  @override
  String get oskSymbols => 'Symbols';

  @override
  String get oskLetters => 'Letters';

  @override
  String get oskDone => 'Done';

  @override
  String get oskCursorHint => 'LB / RB move the cursor';

  @override
  String get oskField => 'Text';

  @override
  String oskHiddenCharacters(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count hidden characters',
      one: '1 hidden character',
      zero: 'empty',
    );
    return '$_temp0';
  }

  @override
  String get oskKeyLower => 'abc';

  @override
  String get oskKeyShifted => 'Abc';

  @override
  String get oskKeyCaps => 'ABC';

  @override
  String get oskKeySymbols => '#+=';

  @override
  String get oskKeySpace => 'space';

  @override
  String get serverClipboardEmpty => 'The clipboard has no text to paste.';

  @override
  String get serverTypeAddress => 'Type the address of your RomM server.';

  @override
  String serverTooOld(String version) {
    return 'RomM $version is too old. RommDeck needs RomM 5.4 or newer.';
  }

  @override
  String serverUnreachable(String url, String error) {
    return 'Could not reach $url. Check the address, and that the server is running and this device is on its network.\n$error';
  }

  @override
  String get serverTitle => 'Your RomM server';

  @override
  String get serverIntro =>
      'Type the address you use to open RomM in a browser, or paste it.';

  @override
  String get serverHint => 'https://romm.example.com';

  @override
  String get serverAddress => 'Server address';

  @override
  String serverAnswered(String version) {
    return 'RomM $version answered.';
  }

  @override
  String get serverPaste => 'Paste';

  @override
  String get commonContinue => 'Continue';

  @override
  String pairConnectedAs(String user) {
    return 'Connected to RomM as $user';
  }

  @override
  String get pairPasteToken => 'Paste a client API token from RomM.';

  @override
  String get pairConnected => 'Connected to RomM';

  @override
  String get pairTokenRefused => 'RomM did not accept that token.';

  @override
  String pairTokenRefusedDetail(String error) {
    return 'RomM did not accept that token: $error';
  }

  @override
  String get pairAskingCode => 'Asking RomM for a code…';

  @override
  String get pairWaiting => 'Waiting for approval';

  @override
  String pairWaitingExpires(String time) {
    return 'Waiting for approval · code expires in $time';
  }

  @override
  String pairApproved(String user) {
    return 'Approved. Signed in as $user';
  }

  @override
  String get pairDenied => 'The request was denied in RomM.';

  @override
  String get pairExpired => 'This code expired.';

  @override
  String pairFailed(String error) {
    return 'Pairing failed: $error';
  }

  @override
  String get pairCancelled => 'Pairing cancelled.';

  @override
  String get pairQrCode => 'Pairing QR code';

  @override
  String get pairScanOrOpen => 'Scan with your phone, or open';

  @override
  String get pairEnterCode => 'and enter this code';

  @override
  String get pairTitle => 'Pair with RomM';

  @override
  String get pairIntro =>
      'Approve RommDeck from a phone or computer that is signed in to RomM.';

  @override
  String pairIntroVersion(String version) {
    return 'Approve RommDeck from a phone or computer that is signed in to RomM (RomM $version).';
  }

  @override
  String get pairUseToken => 'Use a token instead';

  @override
  String get pairGetNewCode => 'Get a new code';

  @override
  String get pairNewCode => 'New code';

  @override
  String get pairTokenTitle => 'Use a token';

  @override
  String get pairTokenIntro =>
      'In RomM, open your profile, create a client API token, and paste it here.';

  @override
  String get pairTokenHint => 'rmm_…';

  @override
  String get pairTokenLabel => 'API token';

  @override
  String get pairWithCode => 'Pair with a code';

  @override
  String get pairConnect => 'Connect';

  @override
  String get rootProblemEmpty => 'Choose a folder.';

  @override
  String get rootProblemHidden =>
      'Emulators can\'t open games in this folder: Android keeps it private to one app. Choose a folder in shared storage, such as /storage/emulated/0/RommDeck/Library.';

  @override
  String get rootProblemNeedsAccess =>
      'RommDeck needs \"All files access\" to keep games in shared storage, where your emulators can open them.';

  @override
  String get rootProblemNotAFolder =>
      'Something that is not a folder is already at that path.';

  @override
  String get rootProblemNotWritableAndroid =>
      'RommDeck can\'t write to this folder. Check that the storage is mounted and that RommDeck has all-files access.';

  @override
  String get rootProblemNotWritable =>
      'RommDeck can\'t write to this folder. Choose one you own.';

  @override
  String libraryStepCheckFailed(String error) {
    return 'Could not check the folder: $error';
  }

  @override
  String get libraryStepUseThisFolder => 'Use this folder';

  @override
  String get libraryStepAnotherFolder => 'Another folder';

  @override
  String get libraryStepTypePath =>
      'Type the folder\'s full path, for example on an SD card: /storage/1234-ABCD/Games. It must be in shared storage, where emulators can open games.';

  @override
  String get libraryStepPathHint => '/storage/…';

  @override
  String get libraryStepCheck => 'Check';

  @override
  String get libraryStepIsDefault => 'New downloads go here now';

  @override
  String get libraryStepCreates => 'RommDeck creates it';

  @override
  String get libraryStepGood =>
      'RommDeck can write here, and your emulators can open games from here.';

  @override
  String get libraryStepLowSpace =>
      'Little space is left on this drive: big games may not fit.';

  @override
  String get libraryStepTitle => 'Where should games go?';

  @override
  String get libraryStepIntroAndroid =>
      'RommDeck keeps downloaded games in shared storage, so your emulators can open them. You can add folders on an SD card later in Settings.';

  @override
  String get libraryStepIntro =>
      'Games download into this folder. You can add more folders later in Settings.';

  @override
  String get libraryStepTypeOther => 'Type another folder…';

  @override
  String get libraryStepChooseOther => 'Choose another folder…';

  @override
  String get libraryStepAllowAccess => 'Allow access';

  @override
  String get libraryStepUseForNew => 'Use for new downloads';

  @override
  String get emulatorsUseProgram => 'Use this program';

  @override
  String get emulatorsPrograms => 'Programs';

  @override
  String emulatorsLocated(String emulator, String path) {
    return '$emulator set to $path';
  }

  @override
  String emulatorsLocateFailed(String error) {
    return 'Could not use that file: $error';
  }

  @override
  String get emulatorsTitle => 'Your emulators';

  @override
  String get emulatorsNoneFound =>
      'RommDeck found no emulators yet. Install one (RetroArch plays most systems), then Rescan.';

  @override
  String emulatorsFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'RommDeck found $count players. It picks the right one for each game; you can change that per platform later.',
      one: 'RommDeck found one player. It picks the right one for each game; you can change that per platform later.',
    );
    return '$_temp0';
  }

  @override
  String emulatorsNotFound(String names) {
    return 'Not found: $names';
  }

  @override
  String get emulatorsRescan => 'Rescan';

  @override
  String emulatorsLocate(String emulator) {
    return 'Locate $emulator…';
  }

  @override
  String get retroarchShared =>
      'RetroArch keeps saves where RommDeck can sync them';

  @override
  String retroarchSavesTo(String path) {
    return 'RetroArch saves to $path';
  }

  @override
  String get retroarchConfirmed =>
      'RommDeck can read it, so your saves will sync.';

  @override
  String get retroarchPrivate =>
      'RetroArch keeps saves where other apps can\'t read them';

  @override
  String retroarchPrivateBody(String path) {
    return 'They are in $path, which Android keeps private to RetroArch, so RommDeck can\'t sync them.';
  }

  @override
  String get retroarchUnreadable =>
      'RommDeck can\'t read RetroArch\'s save folder';

  @override
  String get retroarchUnknown => 'Where does RetroArch keep saves?';

  @override
  String get retroarchUnknownBody =>
      'RommDeck can\'t read RetroArch\'s settings, so it can\'t tell. Newer RetroArch builds keep saves in Android/data, where other apps can\'t read them.';

  @override
  String retroarchStepNumber(int number) {
    return '$number.';
  }

  @override
  String get retroarchStep1 => 'Open RetroArch.';

  @override
  String retroarchStep2(String path) {
    return 'Settings → Directory → Save Files: choose $path.';
  }

  @override
  String retroarchStep3(String path) {
    return 'Settings → Directory → Save States: choose $path.';
  }

  @override
  String retroarchStep4(String button) {
    return 'Come back here and choose \"$button\".';
  }

  @override
  String get retroarchCheckAgain => 'Check again';

  @override
  String get retroarchIveSetIt => 'I\'ve set it';

  @override
  String get firstSyncReadyTitle => 'Your library is ready';

  @override
  String get firstSyncTitle => 'Getting your library';

  @override
  String get firstSyncReadyIntro =>
      'Everything on your RomM server is on this device\'s list. Games download when you play them.';

  @override
  String get firstSyncIntro =>
      'RommDeck is reading your RomM library. It keeps going in the background if you open Home now.';

  @override
  String get firstSyncDone => 'Library synced';

  @override
  String get firstSyncStarting => 'Starting…';

  @override
  String firstSyncSyncing(String what) {
    return 'Syncing $what';
  }

  @override
  String firstSyncProgress(int done, int total) {
    return '$done of $total games';
  }

  @override
  String get firstSyncOffline =>
      'RomM is not answering. RommDeck keeps trying; Home works with what has arrived.';

  @override
  String get firstSyncOpenHome => 'Open Home';

  @override
  String get renameTitle => 'Rename this device';

  @override
  String get renameMessage =>
      'RomM shows this name in its list of devices, and on saves made here.';

  @override
  String get renameLabel => 'Device name';

  @override
  String get renameHint => 'Living room PC';

  @override
  String get renameConfirm => 'Rename';

  @override
  String renameDone(String name) {
    return 'Renamed to $name here and in RomM';
  }

  @override
  String get renameHereOnly =>
      'Saved on this device. RomM gets the new name when this device pairs.';

  @override
  String renameHereOnlyDetail(String error) {
    return 'Saved on this device. RomM could not be told ($error); it gets the new name the next time this device pairs.';
  }

  @override
  String errorCouldNotRename(String error) {
    return 'Could not rename this device: $error';
  }

  @override
  String get optionLight => 'Light';

  @override
  String get optionDark => 'Dark';

  @override
  String get optionAlways => 'Always';

  @override
  String get optionContextual => 'Contextual';

  @override
  String get languageSystem => 'Device language';

  @override
  String get settingsTheme => 'Theme';

  @override
  String get settingsAccent => 'Accent';

  @override
  String get settingsAccentNote =>
      'Borrow the accent colours of another theme.';

  @override
  String get settingsMotionSpeed => 'Motion speed';

  @override
  String settingsSpeedValue(String speed) {
    return '$speed×';
  }

  @override
  String get settingsReduceMotionNote =>
      'Keeps only fades. System follows your device setting.';

  @override
  String get settingsPerformanceEngaged =>
      'On: this device could not keep up with glass.';

  @override
  String get settingsPerformanceAuto =>
      'Glass, until this device cannot keep up.';

  @override
  String get settingsPerformanceOn => 'Solid panels instead of glass.';

  @override
  String get settingsPerformanceOff => 'Always glass.';

  @override
  String get settingsButtonHints => 'Button hints';

  @override
  String get settingsNintendoLayout => 'Nintendo layout';

  @override
  String get settingsNintendoLayoutNote => 'Swaps A with B and X with Y.';

  @override
  String settingsThemeLabel(String theme) {
    return '$theme theme';
  }

  @override
  String get hintChosen => 'Chosen';

  @override
  String settingsAccentLabel(String name) {
    return '$name accent';
  }

  @override
  String get settingsAccentOwn => 'Theme';

  @override
  String get welcomeTitle => 'Welcome to RommDeck';

  @override
  String get welcomeIntro =>
      'Play your RomM library on this device. Your saves, play time and favourites follow you everywhere you play.';

  @override
  String get settingsLanguage => 'Language';

  @override
  String get settingsLanguageNote =>
      'More languages come with community translations.';

  @override
  String get welcomeGetStarted => 'Get started';

  @override
  String get settingsServerAndAccount => 'Server and account';

  @override
  String get settingsServer => 'Server';

  @override
  String get settingsNotConnected => 'Not connected';

  @override
  String get settingsRommVersion => 'RomM version';

  @override
  String get settingsSignedInAs => 'Signed in as';

  @override
  String get settingsConnection => 'Connection';

  @override
  String get settingsOnline => 'Online';

  @override
  String get settingsChangeServer => 'Change server…';

  @override
  String get settingsLibraryFolders => 'Library folders';

  @override
  String get settingsChooseDownloadFolder => 'Choose where new downloads go…';

  @override
  String get settingsAddFolder => 'Add a folder';

  @override
  String get settingsEmulators => 'Emulators';

  @override
  String settingsEmulatorsFound(int count) {
    return '$count found';
  }

  @override
  String get settingsEmulatorSetup => 'Emulator setup…';

  @override
  String get settingsEmulatorsRescanned => 'Emulators rescanned';

  @override
  String get settingsAppearance => 'Appearance';

  @override
  String get settingsSound => 'Sound and music';

  @override
  String get settingsAboutRommDeck => 'About RommDeck';

  @override
  String get settingsVersion => 'Version';

  @override
  String get settingsMode => 'Mode';

  @override
  String get settingsModeDemo => 'Demo library';

  @override
  String get settingsModeConnected => 'Connected to RomM';

  @override
  String get settingsLicence => 'Licence';

  @override
  String get settingsLicenceValue => 'GPL-3.0';

  @override
  String get settingsBuiltWith => 'Built with';

  @override
  String get settingsBuiltWithValue => 'Rust and Flutter';

  @override
  String get settingsExportDiagnostics => 'Export diagnostics';

  @override
  String get settingsExportDiagnosticsNote =>
      'Saves a zip of RommDeck\'s logs and setup for a bug report. It holds no tokens and no server address.';

  @override
  String get settingsShowFrameTimes => 'Show frame times';

  @override
  String get settingsShowFrameTimesNote =>
      'For measuring smoothness: each page\'s frame times on screen, and a line per page in the log. Until RommDeck restarts.';

  @override
  String get settingsSaveHere => 'Save here';

  @override
  String errorCouldNotExportDiagnostics(String error) {
    return 'Could not export diagnostics: $error';
  }

  @override
  String settingsDiagnosticsSavedTo(String path) {
    return 'Diagnostics saved to $path';
  }

  @override
  String get settingsDiagnosticsSaved => 'Diagnostics saved';

  @override
  String settingsDiagnosticsSavedMessage(String path) {
    return 'Attach this file to your bug report. It holds RommDeck\'s logs and setup, without tokens or your server\'s address.\n\n$path';
  }

  @override
  String get settingsAddRootTitle => 'Add a library folder';

  @override
  String get settingsAddRootMessage =>
      'Games can be downloaded to any folder you add. Type its full path.';

  @override
  String get settingsAddRootHint => '/path/to/games';

  @override
  String get settingsAdd => 'Add';

  @override
  String settingsAdded(String path) {
    return 'Added $path';
  }

  @override
  String errorCouldNotAddFolder(String error) {
    return 'Could not add the folder: $error';
  }

  @override
  String get settingsNotInstalled => 'Not installed';

  @override
  String settingsNewDownloadsGoTo(String path) {
    return 'New downloads go to $path';
  }

  @override
  String settingsUseInstead(String path) {
    return 'Use $path instead';
  }

  @override
  String get soundInterface => 'Interface sounds';

  @override
  String get soundInterfaceNote =>
      'Soft clicks, chimes and swishes as you move around, open things and finish downloads. Off on a new install.';

  @override
  String get soundVolume => 'Volume';

  @override
  String get soundTryIt => 'Try it';

  @override
  String get soundTryItNote => 'Plays the sound of a finished download.';

  @override
  String get soundPlayASound => 'Play a sound';

  @override
  String get soundMusicNote => 'Music comes with theme packs.';

  @override
  String get benchmarkTitle => 'Use performance mode?';

  @override
  String get benchmarkMessage =>
      'Glass effects ran slower than this screen refreshes. Performance mode draws solid panels instead, so everything stays smooth. You can change this in Settings, Appearance.';

  @override
  String get benchmarkKeepGlass => 'Keep glass';

  @override
  String get benchmarkUsePerformance => 'Use performance mode';

  @override
  String get benchmarkGettingReady => 'Getting RommDeck ready for this screen';

  @override
  String get frameTimesWaiting => 'Frame times: waiting for frames';

  @override
  String frameTimesHeader(String page, String hz, String budget) {
    return '$page · $hz Hz · budget $budget ms';
  }

  @override
  String frameTimesNow(String p50, String p99, int frames) {
    return 'now   p50 $p50  p99 $p99 ms  ($frames)';
  }

  @override
  String frameTimesPage(String p50, String p99, String over) {
    return 'page  p50 $p50  p99 $p99 ms  $over% over';
  }

  @override
  String frameTimesDetail(String build, String raster, String worst) {
    return 'build $build  raster $raster  worst $worst';
  }

  @override
  String get frameTimesTargetMet => '60 fps ✓';

  @override
  String get frameTimesTargetMissed => '60 fps ✗';

  @override
  String get frameTimesLabel => 'Frame times';
}
