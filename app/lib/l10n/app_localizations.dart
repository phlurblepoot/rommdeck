// ignore_for_file: deprecated_member_use
import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[Locale('en')];

  /// This language's own name for itself (an endonym), shown in the language picker. Never translated into another language.
  ///
  /// In en, this message translates to:
  /// **'English'**
  String get languageName;

  /// The app's name. Not translated.
  ///
  /// In en, this message translates to:
  /// **'RommDeck'**
  String get appTitle;

  /// A file size; size is the number, already formatted.
  ///
  /// In en, this message translates to:
  /// **'{size} {unit, select, b{B} kb{KB} mb{MB} gb{GB} other{TB}}'**
  String formatFileSize(String size, String unit);

  /// A download speed; size is a file size such as "3.2 MB".
  ///
  /// In en, this message translates to:
  /// **'{size}/s'**
  String formatTransferRate(String size);

  /// No description provided for @formatTimeLeftUnderMinute.
  ///
  /// In en, this message translates to:
  /// **'Less than a minute'**
  String get formatTimeLeftUnderMinute;

  /// A duration under an hour.
  ///
  /// In en, this message translates to:
  /// **'{minutes} min'**
  String formatMinutes(String minutes);

  /// A duration in whole hours.
  ///
  /// In en, this message translates to:
  /// **'{hours} h'**
  String formatHours(String hours);

  /// A duration; minutes has two digits ("05").
  ///
  /// In en, this message translates to:
  /// **'{hours} h {minutes} min'**
  String formatHoursMinutes(String hours, String minutes);

  /// No description provided for @formatUnknown.
  ///
  /// In en, this message translates to:
  /// **'Unknown'**
  String get formatUnknown;

  /// No description provided for @formatNotPlayedYet.
  ///
  /// In en, this message translates to:
  /// **'Not played yet'**
  String get formatNotPlayedYet;

  /// No description provided for @formatNever.
  ///
  /// In en, this message translates to:
  /// **'Never'**
  String get formatNever;

  /// No description provided for @formatToday.
  ///
  /// In en, this message translates to:
  /// **'Today'**
  String get formatToday;

  /// No description provided for @formatYesterday.
  ///
  /// In en, this message translates to:
  /// **'Yesterday'**
  String get formatYesterday;

  /// No description provided for @formatDaysAgo.
  ///
  /// In en, this message translates to:
  /// **'{days, plural, one{1 day ago} other{{days} days ago}}'**
  String formatDaysAgo(int days);

  /// Inside a sentence, as in "Played never".
  ///
  /// In en, this message translates to:
  /// **'never'**
  String get formatNeverInSentence;

  /// Inside a sentence, as in "Played today".
  ///
  /// In en, this message translates to:
  /// **'today'**
  String get formatTodayInSentence;

  /// Inside a sentence, as in "Played yesterday".
  ///
  /// In en, this message translates to:
  /// **'yesterday'**
  String get formatYesterdayInSentence;

  /// Inside a sentence, as in "Installed on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'on {date}'**
  String formatOnDate(String date);

  /// An intl DateFormat pattern for dates (https://pub.dev/documentation/intl/latest/intl/DateFormat-class.html). English shows "29 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'d MMM y'**
  String get formatDatePattern;

  /// An intl DateFormat pattern for the time of day ("22:45").
  ///
  /// In en, this message translates to:
  /// **'HH:mm'**
  String get formatTimePattern;

  /// A date and a time of day: "29 Nov 2026, 22:45".
  ///
  /// In en, this message translates to:
  /// **'{date}, {time}'**
  String formatDateAndTime(String date, String time);

  /// No description provided for @noticeSaveUploaded.
  ///
  /// In en, this message translates to:
  /// **'Save synced to RomM'**
  String get noticeSaveUploaded;

  /// No description provided for @noticeSaveDownloaded.
  ///
  /// In en, this message translates to:
  /// **'Loaded the latest save from RomM'**
  String get noticeSaveDownloaded;

  /// No description provided for @noticeSavedOffline.
  ///
  /// In en, this message translates to:
  /// **'Saved on this device; it will sync when RomM is reachable'**
  String get noticeSavedOffline;

  /// No description provided for @noticeSignInRefused.
  ///
  /// In en, this message translates to:
  /// **'RomM did not accept this device\'s sign-in. Reconnect to RomM in Settings.'**
  String get noticeSignInRefused;

  /// reason is a technical error from the system, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can\'t read this game\'s saves ({reason})'**
  String noticeSavesUnreadable(String reason);

  /// reason is one of the downloadFailure… messages.
  ///
  /// In en, this message translates to:
  /// **'{game} could not be downloaded: {reason}'**
  String noticeDownloadFailed(String game, String reason);

  /// No description provided for @noticeDownloadedNeedsEmulator.
  ///
  /// In en, this message translates to:
  /// **'Downloaded. Install an emulator for {platform} to play it.'**
  String noticeDownloadedNeedsEmulator(String platform);

  /// No description provided for @noticeDownloadedFilesMissing.
  ///
  /// In en, this message translates to:
  /// **'The game\'s files are not on this device.'**
  String get noticeDownloadedFilesMissing;

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The save of the last session could not be processed: {detail}'**
  String noticeSessionSaveFailed(String detail);

  /// No description provided for @noticeRemovalsHeld.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 game is no longer listed by RomM. RommDeck keeps it until you confirm.} other{{count} games are no longer listed by RomM. RommDeck keeps them until you confirm.}}'**
  String noticeRemovalsHeld(int count);

  /// No description provided for @noticeKeystoreUnavailable.
  ///
  /// In en, this message translates to:
  /// **'RommDeck could not save your sign-in in the system keystore; you will need to pair again after restarting'**
  String get noticeKeystoreUnavailable;

  /// No description provided for @noticeConflictKeptMine.
  ///
  /// In en, this message translates to:
  /// **'Kept this device\'s save; the other is in the save history'**
  String get noticeConflictKeptMine;

  /// No description provided for @noticeConflictUsedTheirs.
  ///
  /// In en, this message translates to:
  /// **'Using the save from the other device; yours is in the save history'**
  String get noticeConflictUsedTheirs;

  /// No description provided for @noticeConflictKeptBoth.
  ///
  /// In en, this message translates to:
  /// **'Kept both: your save is now a separate playthrough'**
  String get noticeConflictKeptBoth;

  /// No description provided for @noticeConflictPlayedWithoutSync.
  ///
  /// In en, this message translates to:
  /// **'Playing without syncing'**
  String get noticeConflictPlayedWithoutSync;

  /// No description provided for @noticeSyncFinished.
  ///
  /// In en, this message translates to:
  /// **'{games, plural, =0{Everything is in sync} one{Synced 1 game} other{Synced {games} games}}'**
  String noticeSyncFinished(int games);

  /// No description provided for @launchErrorAlreadyRunning.
  ///
  /// In en, this message translates to:
  /// **'This game is already running'**
  String get launchErrorAlreadyRunning;

  /// No description provided for @launchErrorPrivateInstall.
  ///
  /// In en, this message translates to:
  /// **'Emulators can\'t open this copy: an earlier RommDeck build saved it in RommDeck\'s private storage. Uninstall it on this page, then download it again.'**
  String get launchErrorPrivateInstall;

  /// No description provided for @launchErrorWrongInstall.
  ///
  /// In en, this message translates to:
  /// **'{emulator} is installed in a way that can\'t be started on this system'**
  String launchErrorWrongInstall(String emulator);

  /// No description provided for @launchErrorNeedsExtraction.
  ///
  /// In en, this message translates to:
  /// **'{player} can\'t open archives. Delete the game from this device, then download it again so RommDeck unpacks it.'**
  String launchErrorNeedsExtraction(String player);

  /// No description provided for @launchErrorNeedsPlaylist.
  ///
  /// In en, this message translates to:
  /// **'{player} starts multi-disc games from an .m3u playlist, and this game has none'**
  String launchErrorNeedsPlaylist(String player);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The emulator isn\'t set up to start this game ({detail})'**
  String launchErrorSetup(String detail);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not prepare the launch ({detail})'**
  String launchErrorPrepare(String detail);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The emulator did not start ({detail})'**
  String launchErrorStartFailed(String detail);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The save conflict was not resolved, so the game did not start ({detail})'**
  String launchErrorConflictNotResolved(String detail);

  /// No description provided for @downloadFailureOffline.
  ///
  /// In en, this message translates to:
  /// **'RomM can\'t be reached'**
  String get downloadFailureOffline;

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'RomM answered with an error ({detail})'**
  String downloadFailureServer(String detail);

  /// No description provided for @downloadFailureNotOnServer.
  ///
  /// In en, this message translates to:
  /// **'The file is no longer on RomM'**
  String get downloadFailureNotOnServer;

  /// No description provided for @downloadFailureSignInRefused.
  ///
  /// In en, this message translates to:
  /// **'RomM did not accept the sign-in; reconnect, then retry'**
  String get downloadFailureSignInRefused;

  /// No description provided for @downloadFailureDiskFull.
  ///
  /// In en, this message translates to:
  /// **'The library folder\'s drive is full'**
  String get downloadFailureDiskFull;

  /// needed and available are file sizes such as "1.2 GB".
  ///
  /// In en, this message translates to:
  /// **'Not enough free space: {needed} needed, {available} free'**
  String downloadFailureNotEnoughSpace(String needed, String available);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'A file could not be written ({detail})'**
  String downloadFailureWriteFailed(String detail);

  /// detail is a technical description of the mismatch, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'{detail}. It failed verification twice; the server\'s checksum may be out of date (rescan the game in RomM), then retry'**
  String downloadFailureChecksum(String detail);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The game could not be unpacked ({detail})'**
  String downloadFailureExtractFailed(String detail);

  /// No description provided for @downloadFailureChangedOnServer.
  ///
  /// In en, this message translates to:
  /// **'{file} changed on the server; refresh the library and try again'**
  String downloadFailureChangedOnServer(String file);

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'The transfer was cut short ({detail})'**
  String downloadFailureInterrupted(String detail);

  /// No description provided for @downloadFailureUnknown.
  ///
  /// In en, this message translates to:
  /// **'The download failed'**
  String get downloadFailureUnknown;

  /// No description provided for @downloadStateQueued.
  ///
  /// In en, this message translates to:
  /// **'Waiting'**
  String get downloadStateQueued;

  /// No description provided for @downloadStateDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading'**
  String get downloadStateDownloading;

  /// No description provided for @downloadStatePaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get downloadStatePaused;

  /// No description provided for @downloadStateVerifying.
  ///
  /// In en, this message translates to:
  /// **'Checking files'**
  String get downloadStateVerifying;

  /// No description provided for @downloadStateExtracting.
  ///
  /// In en, this message translates to:
  /// **'Unpacking'**
  String get downloadStateExtracting;

  /// No description provided for @downloadStateFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get downloadStateFailed;

  /// No description provided for @toastGameReady.
  ///
  /// In en, this message translates to:
  /// **'{game} is ready to play'**
  String toastGameReady(String game);

  /// No description provided for @toastSaveConflict.
  ///
  /// In en, this message translates to:
  /// **'Save conflict in {game}'**
  String toastSaveConflict(String game);

  /// A screen reader action that opens an item's options menu (the X button).
  ///
  /// In en, this message translates to:
  /// **'Options'**
  String get a11yOptionsAction;

  /// No description provided for @tabHome.
  ///
  /// In en, this message translates to:
  /// **'Home'**
  String get tabHome;

  /// No description provided for @tabLibrary.
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get tabLibrary;

  /// No description provided for @tabDownloads.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get tabDownloads;

  /// No description provided for @tabSettings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get tabSettings;

  /// Button hint: what the Back button (B) does.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get hintBack;

  /// Button hint: Back closes the open panel or dialog.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get hintClose;

  /// Button hint: Back cancels.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get hintCancel;

  /// Button hint: the X button opens the focused item's options.
  ///
  /// In en, this message translates to:
  /// **'Options'**
  String get hintOptions;

  /// Button hint: the Select button opens the page's quick menu.
  ///
  /// In en, this message translates to:
  /// **'Quick menu'**
  String get hintQuickMenu;

  /// Button hint: the Y button opens search.
  ///
  /// In en, this message translates to:
  /// **'Search'**
  String get hintSearch;

  /// Button hint: what Confirm (A) does when the item does not say.
  ///
  /// In en, this message translates to:
  /// **'Select'**
  String get hintSelect;

  /// No description provided for @onboardingStepOf.
  ///
  /// In en, this message translates to:
  /// **'Step {step} of {count}'**
  String onboardingStepOf(int step, int count);

  /// No description provided for @installInstalled.
  ///
  /// In en, this message translates to:
  /// **'Installed'**
  String get installInstalled;

  /// No description provided for @installDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading {percent}%'**
  String installDownloading(int percent);

  /// No description provided for @installPaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get installPaused;

  /// No description provided for @installQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued'**
  String get installQueued;

  /// No description provided for @installFailed.
  ///
  /// In en, this message translates to:
  /// **'Download failed'**
  String get installFailed;

  /// No description provided for @installMissing.
  ///
  /// In en, this message translates to:
  /// **'Files missing'**
  String get installMissing;

  /// No description provided for @installOrphaned.
  ///
  /// In en, this message translates to:
  /// **'Removed from RomM'**
  String get installOrphaned;

  /// No description provided for @installNotInstalled.
  ///
  /// In en, this message translates to:
  /// **'On RomM'**
  String get installNotInstalled;

  /// No description provided for @saveStatusSynced.
  ///
  /// In en, this message translates to:
  /// **'Save synced'**
  String get saveStatusSynced;

  /// No description provided for @saveStatusPending.
  ///
  /// In en, this message translates to:
  /// **'Sync waiting'**
  String get saveStatusPending;

  /// No description provided for @saveStatusConflict.
  ///
  /// In en, this message translates to:
  /// **'Save conflict'**
  String get saveStatusConflict;

  /// No description provided for @saveStatusOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline'**
  String get saveStatusOffline;

  /// No description provided for @saveStatusNone.
  ///
  /// In en, this message translates to:
  /// **'No save'**
  String get saveStatusNone;

  /// Joins two parts of a screen-reader label, as a list in this language.
  ///
  /// In en, this message translates to:
  /// **'{first}, {second}'**
  String a11yJoin(String first, String second);

  /// Screen reader: a game's install state.
  ///
  /// In en, this message translates to:
  /// **'installed'**
  String get a11yInstalled;

  /// No description provided for @a11yDownloading.
  ///
  /// In en, this message translates to:
  /// **'downloading, {percent} percent'**
  String a11yDownloading(int percent);

  /// No description provided for @a11yPaused.
  ///
  /// In en, this message translates to:
  /// **'download paused at {percent} percent'**
  String a11yPaused(int percent);

  /// No description provided for @a11yQueued.
  ///
  /// In en, this message translates to:
  /// **'waiting to download'**
  String get a11yQueued;

  /// No description provided for @a11yDownloadFailed.
  ///
  /// In en, this message translates to:
  /// **'download failed'**
  String get a11yDownloadFailed;

  /// No description provided for @a11yFilesMissing.
  ///
  /// In en, this message translates to:
  /// **'files missing'**
  String get a11yFilesMissing;

  /// No description provided for @a11yRemovedFromRomm.
  ///
  /// In en, this message translates to:
  /// **'removed from RomM'**
  String get a11yRemovedFromRomm;

  /// No description provided for @a11yNotDownloaded.
  ///
  /// In en, this message translates to:
  /// **'not downloaded'**
  String get a11yNotDownloaded;

  /// No description provided for @a11yFavourite.
  ///
  /// In en, this message translates to:
  /// **'favourite'**
  String get a11yFavourite;

  /// No description provided for @a11ySaveConflict.
  ///
  /// In en, this message translates to:
  /// **'save conflict'**
  String get a11ySaveConflict;

  /// No description provided for @a11ySaveWaiting.
  ///
  /// In en, this message translates to:
  /// **'save waiting to sync'**
  String get a11ySaveWaiting;

  /// Button hint: Confirm opens the focused item.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get hintOpen;

  /// Button hint: Confirm turns the focused setting on.
  ///
  /// In en, this message translates to:
  /// **'Turn on'**
  String get hintTurnOn;

  /// Button hint: Confirm turns the focused setting off.
  ///
  /// In en, this message translates to:
  /// **'Turn off'**
  String get hintTurnOff;

  /// Button hint: Confirm picks the focused option.
  ///
  /// In en, this message translates to:
  /// **'Choose'**
  String get hintChoose;

  /// Button hint: Confirm starts typing in the focused text field.
  ///
  /// In en, this message translates to:
  /// **'Type'**
  String get hintType;

  /// No description provided for @commonCancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get commonCancel;

  /// No description provided for @commonOk.
  ///
  /// In en, this message translates to:
  /// **'OK'**
  String get commonOk;

  /// No description provided for @commonTryAgain.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get commonTryAgain;

  /// No description provided for @errorSomethingWentWrong.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong'**
  String get errorSomethingWentWrong;

  /// Screen reader: the shaded area around an open panel closes it.
  ///
  /// In en, this message translates to:
  /// **'Close {panel}'**
  String panelClose(String panel);

  /// A label above the game's name; written in capitals in English.
  ///
  /// In en, this message translates to:
  /// **'NOW PLAYING'**
  String get nowPlayingTitle;

  /// Stands in for the game's name while it loads.
  ///
  /// In en, this message translates to:
  /// **'Your game'**
  String get nowPlayingYourGame;

  /// Screen reader: time is minutes and seconds, "12:05".
  ///
  /// In en, this message translates to:
  /// **'Playing for {time}'**
  String nowPlayingElapsed(String time);

  /// No description provided for @nowPlayingSyncNote.
  ///
  /// In en, this message translates to:
  /// **'RommDeck syncs your save to RomM when you quit the game.'**
  String get nowPlayingSyncNote;

  /// No description provided for @nowPlayingHide.
  ///
  /// In en, this message translates to:
  /// **'Hide'**
  String get nowPlayingHide;

  /// No description provided for @signOutTitle.
  ///
  /// In en, this message translates to:
  /// **'Sign out of RomM?'**
  String get signOutTitle;

  /// No description provided for @signOutMessage.
  ///
  /// In en, this message translates to:
  /// **'Downloaded games and saves stay on this device. You can pair again at any time.'**
  String get signOutMessage;

  /// No description provided for @signOutConfirm.
  ///
  /// In en, this message translates to:
  /// **'Sign out'**
  String get signOutConfirm;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not sign out: {error}'**
  String errorCouldNotSignOut(String error);

  /// No description provided for @notificationsTitle.
  ///
  /// In en, this message translates to:
  /// **'Notifications'**
  String get notificationsTitle;

  /// No description provided for @notificationsEmpty.
  ///
  /// In en, this message translates to:
  /// **'Nothing new'**
  String get notificationsEmpty;

  /// No description provided for @notificationsClearAll.
  ///
  /// In en, this message translates to:
  /// **'Clear all'**
  String get notificationsClearAll;

  /// No description provided for @menuSettings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get menuSettings;

  /// No description provided for @menuDownloads.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get menuDownloads;

  /// No description provided for @menuSyncCenter.
  ///
  /// In en, this message translates to:
  /// **'Sync center'**
  String get menuSyncCenter;

  /// No description provided for @menuSearch.
  ///
  /// In en, this message translates to:
  /// **'Search'**
  String get menuSearch;

  /// No description provided for @menuHelp.
  ///
  /// In en, this message translates to:
  /// **'Help and about'**
  String get menuHelp;

  /// No description provided for @menuSignOut.
  ///
  /// In en, this message translates to:
  /// **'Sign out'**
  String get menuSignOut;

  /// No description provided for @menuQuit.
  ///
  /// In en, this message translates to:
  /// **'Quit RommDeck'**
  String get menuQuit;

  /// No description provided for @menuSignedIn.
  ///
  /// In en, this message translates to:
  /// **'Signed in as {user}'**
  String menuSignedIn(String user);

  /// No description provided for @menuSignedInDemo.
  ///
  /// In en, this message translates to:
  /// **'Signed in as {user} (demo library)'**
  String menuSignedInDemo(String user);

  /// No description provided for @helpConfirm.
  ///
  /// In en, this message translates to:
  /// **'Open, confirm'**
  String get helpConfirm;

  /// No description provided for @helpBack.
  ///
  /// In en, this message translates to:
  /// **'Back, close'**
  String get helpBack;

  /// No description provided for @helpOptions.
  ///
  /// In en, this message translates to:
  /// **'Options for the focused item'**
  String get helpOptions;

  /// No description provided for @helpSearch.
  ///
  /// In en, this message translates to:
  /// **'Search'**
  String get helpSearch;

  /// No description provided for @helpTabPrev.
  ///
  /// In en, this message translates to:
  /// **'Previous tab'**
  String get helpTabPrev;

  /// No description provided for @helpTabNext.
  ///
  /// In en, this message translates to:
  /// **'Next tab'**
  String get helpTabNext;

  /// No description provided for @helpPanelLeft.
  ///
  /// In en, this message translates to:
  /// **'Activity: downloads and sync'**
  String get helpPanelLeft;

  /// No description provided for @helpPanelRight.
  ///
  /// In en, this message translates to:
  /// **'Quick settings'**
  String get helpPanelRight;

  /// No description provided for @helpStart.
  ///
  /// In en, this message translates to:
  /// **'This menu'**
  String get helpStart;

  /// No description provided for @helpSelect.
  ///
  /// In en, this message translates to:
  /// **'Menu for the current page'**
  String get helpSelect;

  /// No description provided for @helpLetterPrev.
  ///
  /// In en, this message translates to:
  /// **'Previous letter in long lists'**
  String get helpLetterPrev;

  /// No description provided for @helpLetterNext.
  ///
  /// In en, this message translates to:
  /// **'Next letter in long lists'**
  String get helpLetterNext;

  /// No description provided for @helpYourController.
  ///
  /// In en, this message translates to:
  /// **'Your controller'**
  String get helpYourController;

  /// No description provided for @helpNoController.
  ///
  /// In en, this message translates to:
  /// **'No controller connected: showing Xbox names'**
  String get helpNoController;

  /// No description provided for @helpControls.
  ///
  /// In en, this message translates to:
  /// **'Controls'**
  String get helpControls;

  /// No description provided for @helpAbout.
  ///
  /// In en, this message translates to:
  /// **'About'**
  String get helpAbout;

  /// No description provided for @helpVersion.
  ///
  /// In en, this message translates to:
  /// **'RommDeck {version}'**
  String helpVersion(String version);

  /// No description provided for @helpLicence.
  ///
  /// In en, this message translates to:
  /// **'Free software under the GPL-3.0. Your library lives on your RomM server.'**
  String get helpLicence;

  /// No description provided for @quickSettingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Quick settings'**
  String get quickSettingsTitle;

  /// No description provided for @quickSettingsAll.
  ///
  /// In en, this message translates to:
  /// **'All appearance settings'**
  String get quickSettingsAll;

  /// No description provided for @settingsLightOrDark.
  ///
  /// In en, this message translates to:
  /// **'Light or dark'**
  String get settingsLightOrDark;

  /// The visual theme: colours, fonts, icons and tile shape.
  ///
  /// In en, this message translates to:
  /// **'Look'**
  String get settingsLook;

  /// No description provided for @settingsReduceMotion.
  ///
  /// In en, this message translates to:
  /// **'Reduce motion'**
  String get settingsReduceMotion;

  /// No description provided for @settingsPerformanceMode.
  ///
  /// In en, this message translates to:
  /// **'Performance mode'**
  String get settingsPerformanceMode;

  /// A choice that follows the device's own setting.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get optionSystem;

  /// No description provided for @optionOn.
  ///
  /// In en, this message translates to:
  /// **'On'**
  String get optionOn;

  /// No description provided for @optionOff.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get optionOff;

  /// No description provided for @optionAuto.
  ///
  /// In en, this message translates to:
  /// **'Auto'**
  String get optionAuto;

  /// Button hint: Confirm uses the focused look.
  ///
  /// In en, this message translates to:
  /// **'Use'**
  String get hintUse;

  /// No description provided for @freeSpaceTitle.
  ///
  /// In en, this message translates to:
  /// **'Free up space'**
  String get freeSpaceTitle;

  /// The LT panel: downloads and sync.
  ///
  /// In en, this message translates to:
  /// **'Activity'**
  String get activityTitle;

  /// No description provided for @statusMenu.
  ///
  /// In en, this message translates to:
  /// **'Menu'**
  String get statusMenu;

  /// No description provided for @syncStateSynced.
  ///
  /// In en, this message translates to:
  /// **'Synced'**
  String get syncStateSynced;

  /// No description provided for @syncStateSyncing.
  ///
  /// In en, this message translates to:
  /// **'Syncing'**
  String get syncStateSyncing;

  /// No description provided for @syncStateWaiting.
  ///
  /// In en, this message translates to:
  /// **'Waiting to upload'**
  String get syncStateWaiting;

  /// No description provided for @syncStateOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline'**
  String get syncStateOffline;

  /// No description provided for @syncStateConflict.
  ///
  /// In en, this message translates to:
  /// **'Conflict'**
  String get syncStateConflict;

  /// Screen reader: the status bar's sync indicator; state is one of the syncState… messages.
  ///
  /// In en, this message translates to:
  /// **'Sync: {state}'**
  String statusSync(String state);

  /// No description provided for @statusSyncCount.
  ///
  /// In en, this message translates to:
  /// **'Sync: {state}, {count}'**
  String statusSyncCount(String state, int count);

  /// No description provided for @statusDownloading.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 downloading, {percent} percent} other{{count} downloading, {percent} percent}}'**
  String statusDownloading(int count, int percent);

  /// No description provided for @statusNotificationsUnread.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{Notifications, 1 new} other{Notifications, {count} new}}'**
  String statusNotificationsUnread(int count);

  /// No description provided for @networkWifi.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi'**
  String get networkWifi;

  /// No description provided for @networkWired.
  ///
  /// In en, this message translates to:
  /// **'Wired network'**
  String get networkWired;

  /// No description provided for @networkMobile.
  ///
  /// In en, this message translates to:
  /// **'Mobile data'**
  String get networkMobile;

  /// No description provided for @networkNone.
  ///
  /// In en, this message translates to:
  /// **'No network'**
  String get networkNone;

  /// No description provided for @networkOther.
  ///
  /// In en, this message translates to:
  /// **'Connected'**
  String get networkOther;

  /// No description provided for @networkUnknown.
  ///
  /// In en, this message translates to:
  /// **'Network unknown'**
  String get networkUnknown;

  /// No description provided for @batteryLevel.
  ///
  /// In en, this message translates to:
  /// **'Battery {percent}%'**
  String batteryLevel(int percent);

  /// No description provided for @batteryCharging.
  ///
  /// In en, this message translates to:
  /// **'Battery {percent}%, charging'**
  String batteryCharging(int percent);

  /// The battery level next to its icon.
  ///
  /// In en, this message translates to:
  /// **'{percent}%'**
  String batteryPercent(int percent);

  /// No description provided for @activityNothingDownloading.
  ///
  /// In en, this message translates to:
  /// **'Nothing downloading'**
  String get activityNothingDownloading;

  /// No description provided for @activityAllDownloads.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{All 1 download} other{All {count} downloads}}'**
  String activityAllDownloads(int count);

  /// No description provided for @activityOpenDownloads.
  ///
  /// In en, this message translates to:
  /// **'Open Downloads'**
  String get activityOpenDownloads;

  /// No description provided for @activitySync.
  ///
  /// In en, this message translates to:
  /// **'Sync'**
  String get activitySync;

  /// No description provided for @activityOpenSyncCenter.
  ///
  /// In en, this message translates to:
  /// **'Open Sync center'**
  String get activityOpenSyncCenter;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Sync status unavailable: {error}'**
  String syncUnavailable(String error);

  /// No description provided for @syncChecking.
  ///
  /// In en, this message translates to:
  /// **'Checking sync…'**
  String get syncChecking;

  /// No description provided for @syncConflicts.
  ///
  /// In en, this message translates to:
  /// **'Conflicts'**
  String get syncConflicts;

  /// No description provided for @syncWaitingTitle.
  ///
  /// In en, this message translates to:
  /// **'Waiting to sync'**
  String get syncWaitingTitle;

  /// No description provided for @syncNothingWaiting.
  ///
  /// In en, this message translates to:
  /// **'Nothing waiting'**
  String get syncNothingWaiting;

  /// No description provided for @syncLastSynced.
  ///
  /// In en, this message translates to:
  /// **'Last synced'**
  String get syncLastSynced;

  /// No description provided for @syncNoneYet.
  ///
  /// In en, this message translates to:
  /// **'No saves synced yet'**
  String get syncNoneYet;

  /// No description provided for @syncHeadlineSynced.
  ///
  /// In en, this message translates to:
  /// **'Everything is in sync'**
  String get syncHeadlineSynced;

  /// No description provided for @syncHeadlineSyncing.
  ///
  /// In en, this message translates to:
  /// **'Syncing…'**
  String get syncHeadlineSyncing;

  /// No description provided for @syncHeadlineWaiting.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 game waits to sync} other{{count} games wait to sync}}'**
  String syncHeadlineWaiting(int count);

  /// No description provided for @syncHeadlineOfflineWaiting.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{Offline: 1 game waits for the server} other{Offline: {count} games wait for the server}}'**
  String syncHeadlineOfflineWaiting(int count);

  /// No description provided for @syncHeadlineConflicts.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 save conflict needs you} other{{count} save conflicts need you}}'**
  String syncHeadlineConflicts(int count);

  /// when is a date and time, or "Never".
  ///
  /// In en, this message translates to:
  /// **'Last sync: {when}'**
  String syncLastSync(String when);

  /// No description provided for @syncNow.
  ///
  /// In en, this message translates to:
  /// **'Sync now'**
  String get syncNow;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not sync: {error}'**
  String errorCouldNotSync(String error);

  /// Inside a sentence: "Saves differ between this device and another device".
  ///
  /// In en, this message translates to:
  /// **'another device'**
  String get syncAnotherDevice;

  /// No description provided for @syncConflictSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Saves differ between this device and {device}'**
  String syncConflictSubtitle(String device);

  /// No description provided for @syncResolve.
  ///
  /// In en, this message translates to:
  /// **'Resolve'**
  String get syncResolve;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not resolve the conflict: {error}'**
  String errorCouldNotResolveConflict(String error);

  /// No description provided for @syncWaitOffline.
  ///
  /// In en, this message translates to:
  /// **'Waiting for the server'**
  String get syncWaitOffline;

  /// No description provided for @syncWaitRetry.
  ///
  /// In en, this message translates to:
  /// **'Will try again'**
  String get syncWaitRetry;

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Will try again: {detail}'**
  String syncWaitRetryDetail(String detail);

  /// No description provided for @syncWaitReconnect.
  ///
  /// In en, this message translates to:
  /// **'Sign in again in Settings'**
  String get syncWaitReconnect;

  /// No description provided for @syncWaitUnreadable.
  ///
  /// In en, this message translates to:
  /// **'Cannot read the save folder'**
  String get syncWaitUnreadable;

  /// detail is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Cannot read the save folder: {detail}'**
  String syncWaitUnreadableDetail(String detail);

  /// No description provided for @syncWaitingSince.
  ///
  /// In en, this message translates to:
  /// **'{reason} · since {when}'**
  String syncWaitingSince(String reason, String when);

  /// received and total are file sizes such as "1.2 GB".
  ///
  /// In en, this message translates to:
  /// **'{percent}% · {received} of {total}'**
  String downloadProgress(int percent, String received, String total);

  /// No description provided for @hintResume.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get hintResume;

  /// No description provided for @hintPause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get hintPause;

  /// No description provided for @downloadResumeGame.
  ///
  /// In en, this message translates to:
  /// **'Resume {game}'**
  String downloadResumeGame(String game);

  /// No description provided for @downloadPauseGame.
  ///
  /// In en, this message translates to:
  /// **'Pause {game}'**
  String downloadPauseGame(String game);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not start {game}: {error}'**
  String errorCouldNotStart(String game, String error);

  /// No description provided for @needsDownloadTitle.
  ///
  /// In en, this message translates to:
  /// **'Download {game}?'**
  String needsDownloadTitle(String game);

  /// No description provided for @needsDownloadMessage.
  ///
  /// In en, this message translates to:
  /// **'{game} is not on this device yet. RommDeck can download it from RomM and start it when it is ready.'**
  String needsDownloadMessage(String game);

  /// No description provided for @needsEmulatorTitle.
  ///
  /// In en, this message translates to:
  /// **'No player for {platform}'**
  String needsEmulatorTitle(String platform);

  /// No description provided for @needsEmulatorMessage.
  ///
  /// In en, this message translates to:
  /// **'RommDeck starts games in an emulator installed on this device, and none of the ones it knows can run {platform} games here yet. Install one (RetroArch covers most systems), then open Settings → Emulators and choose Rescan. If it is already installed somewhere RommDeck did not look, choose Locate there instead.'**
  String needsEmulatorMessage(String platform);

  /// No description provided for @needsEmulatorOpenSettings.
  ///
  /// In en, this message translates to:
  /// **'Open Settings'**
  String get needsEmulatorOpenSettings;

  /// No description provided for @toastDownloadingThenPlay.
  ///
  /// In en, this message translates to:
  /// **'Downloading {game}. It starts when ready.'**
  String toastDownloadingThenPlay(String game);

  /// No description provided for @toastDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading {game}'**
  String toastDownloading(String game);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not download {game}: {error}'**
  String errorCouldNotDownload(String game, String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not update favourites: {error}'**
  String errorCouldNotUpdateFavourites(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not pause: {error}'**
  String errorCouldNotPause(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not resume: {error}'**
  String errorCouldNotResume(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not cancel: {error}'**
  String errorCouldNotCancel(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not delete {game}: {error}'**
  String errorCouldNotDelete(String game, String error);

  /// No description provided for @uninstallTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete {game} from this device?'**
  String uninstallTitle(String game);

  /// No description provided for @uninstallMessage.
  ///
  /// In en, this message translates to:
  /// **'The game stays in your RomM library and can be downloaded again. Saves are kept.'**
  String get uninstallMessage;

  /// No description provided for @uninstallConfirm.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get uninstallConfirm;

  /// No description provided for @gamePlay.
  ///
  /// In en, this message translates to:
  /// **'Play'**
  String get gamePlay;

  /// No description provided for @gameDownloadAndPlay.
  ///
  /// In en, this message translates to:
  /// **'Download and play'**
  String get gameDownloadAndPlay;

  /// No description provided for @gamePauseDownload.
  ///
  /// In en, this message translates to:
  /// **'Pause download'**
  String get gamePauseDownload;

  /// No description provided for @gameResumeDownload.
  ///
  /// In en, this message translates to:
  /// **'Resume download'**
  String get gameResumeDownload;

  /// No description provided for @gameCancelDownload.
  ///
  /// In en, this message translates to:
  /// **'Cancel download'**
  String get gameCancelDownload;

  /// No description provided for @gameDownloadOnly.
  ///
  /// In en, this message translates to:
  /// **'Download only'**
  String get gameDownloadOnly;

  /// No description provided for @gameRemoveFavourite.
  ///
  /// In en, this message translates to:
  /// **'Remove from favourites'**
  String get gameRemoveFavourite;

  /// No description provided for @gameAddFavourite.
  ///
  /// In en, this message translates to:
  /// **'Add to favourites'**
  String get gameAddFavourite;

  /// No description provided for @gameDetails.
  ///
  /// In en, this message translates to:
  /// **'Details'**
  String get gameDetails;

  /// No description provided for @gameDeleteFromDevice.
  ///
  /// In en, this message translates to:
  /// **'Delete from this device'**
  String get gameDeleteFromDevice;

  /// Shown in capitals over the card of this device's save.
  ///
  /// In en, this message translates to:
  /// **'On this device'**
  String get conflictOnThisDevice;

  /// No description provided for @conflictThisDevice.
  ///
  /// In en, this message translates to:
  /// **'This device'**
  String get conflictThisDevice;

  /// No description provided for @conflictKeepMine.
  ///
  /// In en, this message translates to:
  /// **'Keep mine'**
  String get conflictKeepMine;

  /// Shown in capitals over the card of the save on the server.
  ///
  /// In en, this message translates to:
  /// **'On RomM'**
  String get conflictOnRomm;

  /// No description provided for @conflictAnotherDevice.
  ///
  /// In en, this message translates to:
  /// **'Another device'**
  String get conflictAnotherDevice;

  /// No description provided for @conflictUseTheirs.
  ///
  /// In en, this message translates to:
  /// **'Use theirs'**
  String get conflictUseTheirs;

  /// No description provided for @conflictTitle.
  ///
  /// In en, this message translates to:
  /// **'Save conflict'**
  String get conflictTitle;

  /// slot is the save slot's name, such as "autosave".
  ///
  /// In en, this message translates to:
  /// **'{game} ({slot}) changed here and on another device since the last sync. Choose which save to continue from. The other one stays in the save history.'**
  String conflictMessage(String game, String slot);

  /// No description provided for @conflictKeepBoth.
  ///
  /// In en, this message translates to:
  /// **'Keep both'**
  String get conflictKeepBoth;

  /// No description provided for @conflictPlayWithoutSync.
  ///
  /// In en, this message translates to:
  /// **'Play without syncing'**
  String get conflictPlayWithoutSync;

  /// Label before when a save was made.
  ///
  /// In en, this message translates to:
  /// **'Saved'**
  String get conflictSaved;

  /// Label before how long the session that made a save was played.
  ///
  /// In en, this message translates to:
  /// **'Played'**
  String get conflictPlayed;

  /// duration is a play time such as "1 h 15 min".
  ///
  /// In en, this message translates to:
  /// **'Played {duration}'**
  String libraryPlayedFor(String duration);

  /// An intl DateFormat pattern for a month of a year ("Nov 2026").
  ///
  /// In en, this message translates to:
  /// **'MMM y'**
  String get formatMonthPattern;

  /// No description provided for @layoutGrid.
  ///
  /// In en, this message translates to:
  /// **'Grid'**
  String get layoutGrid;

  /// No description provided for @layoutCarousel.
  ///
  /// In en, this message translates to:
  /// **'Carousel'**
  String get layoutCarousel;

  /// No description provided for @layoutRows.
  ///
  /// In en, this message translates to:
  /// **'Rows'**
  String get layoutRows;

  /// No description provided for @layoutList.
  ///
  /// In en, this message translates to:
  /// **'List'**
  String get layoutList;

  /// No description provided for @layoutShowcase.
  ///
  /// In en, this message translates to:
  /// **'Showcase'**
  String get layoutShowcase;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not remember the layout: {error}'**
  String errorCouldNotRememberLayout(String error);

  /// No description provided for @sortName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get sortName;

  /// No description provided for @sortLastPlayed.
  ///
  /// In en, this message translates to:
  /// **'Last played'**
  String get sortLastPlayed;

  /// No description provided for @sortRecentlyAdded.
  ///
  /// In en, this message translates to:
  /// **'Recently added'**
  String get sortRecentlyAdded;

  /// No description provided for @sortReleaseDate.
  ///
  /// In en, this message translates to:
  /// **'Release date'**
  String get sortReleaseDate;

  /// No description provided for @sortAToZ.
  ///
  /// In en, this message translates to:
  /// **'A to Z'**
  String get sortAToZ;

  /// No description provided for @sortZToA.
  ///
  /// In en, this message translates to:
  /// **'Z to A'**
  String get sortZToA;

  /// No description provided for @sortMostRecentFirst.
  ///
  /// In en, this message translates to:
  /// **'Most recent first'**
  String get sortMostRecentFirst;

  /// No description provided for @sortLeastRecentFirst.
  ///
  /// In en, this message translates to:
  /// **'Least recent first'**
  String get sortLeastRecentFirst;

  /// No description provided for @sortNewestFirst.
  ///
  /// In en, this message translates to:
  /// **'Newest first'**
  String get sortNewestFirst;

  /// No description provided for @sortOldestFirst.
  ///
  /// In en, this message translates to:
  /// **'Oldest first'**
  String get sortOldestFirst;

  /// No description provided for @rowContinuePlaying.
  ///
  /// In en, this message translates to:
  /// **'Continue playing'**
  String get rowContinuePlaying;

  /// No description provided for @rowInstalled.
  ///
  /// In en, this message translates to:
  /// **'Installed'**
  String get rowInstalled;

  /// No description provided for @rowRecentlyAdded.
  ///
  /// In en, this message translates to:
  /// **'Recently added'**
  String get rowRecentlyAdded;

  /// No description provided for @rowAllGames.
  ///
  /// In en, this message translates to:
  /// **'All games'**
  String get rowAllGames;

  /// games is a count of games such as "24 games".
  ///
  /// In en, this message translates to:
  /// **'{games} · {installed} installed'**
  String libraryGamesInstalled(String games, int installed);

  /// No description provided for @libraryCollection.
  ///
  /// In en, this message translates to:
  /// **'Collection'**
  String get libraryCollection;

  /// No description provided for @libraryFolders.
  ///
  /// In en, this message translates to:
  /// **'Folders'**
  String get libraryFolders;

  /// No description provided for @libraryPlatforms.
  ///
  /// In en, this message translates to:
  /// **'Platforms'**
  String get libraryPlatforms;

  /// No description provided for @libraryInstalledCount.
  ///
  /// In en, this message translates to:
  /// **'{count} installed'**
  String libraryInstalledCount(int count);

  /// No description provided for @libraryOnThisDevice.
  ///
  /// In en, this message translates to:
  /// **'{count} on this device'**
  String libraryOnThisDevice(int count);

  /// No description provided for @libraryPlayedLately.
  ///
  /// In en, this message translates to:
  /// **'Played lately'**
  String get libraryPlayedLately;

  /// No description provided for @libraryInThisFolder.
  ///
  /// In en, this message translates to:
  /// **'In this folder'**
  String get libraryInThisFolder;

  /// Screen reader, after a game's name: when is "today", "3 days ago" or "on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'played {when}'**
  String libraryPlayedWhen(String when);

  /// state is an install state such as "Installed".
  ///
  /// In en, this message translates to:
  /// **'{platform} · {state}'**
  String libraryPlatformAndState(String platform, String state);

  /// when is "today", "3 days ago" or "on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'Synced {when}'**
  String librarySyncedWhen(String when);

  /// No description provided for @gameFavourite.
  ///
  /// In en, this message translates to:
  /// **'Favourite'**
  String get gameFavourite;

  /// No description provided for @smartFavourites.
  ///
  /// In en, this message translates to:
  /// **'Favourites'**
  String get smartFavourites;

  /// No description provided for @smartNeverPlayed.
  ///
  /// In en, this message translates to:
  /// **'Never played'**
  String get smartNeverPlayed;

  /// No description provided for @widgetRecentlyPlayed.
  ///
  /// In en, this message translates to:
  /// **'Recently played'**
  String get widgetRecentlyPlayed;

  /// No description provided for @widgetSyncStatus.
  ///
  /// In en, this message translates to:
  /// **'Sync status'**
  String get widgetSyncStatus;

  /// No description provided for @widgetClock.
  ///
  /// In en, this message translates to:
  /// **'Clock'**
  String get widgetClock;

  /// No description provided for @widgetRommStats.
  ///
  /// In en, this message translates to:
  /// **'RomM stats'**
  String get widgetRommStats;

  /// No description provided for @homeFolder.
  ///
  /// In en, this message translates to:
  /// **'Folder'**
  String get homeFolder;

  /// No description provided for @homeTile.
  ///
  /// In en, this message translates to:
  /// **'Tile'**
  String get homeTile;

  /// No description provided for @gamesCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 game} other{{count} games}}'**
  String gamesCount(int count);

  /// Button hint in Home's edit mode: Confirm puts the picked-up tile down.
  ///
  /// In en, this message translates to:
  /// **'Put down'**
  String get homeEditPutDown;

  /// Button hint in Home's edit mode: Confirm picks the tile up to move it.
  ///
  /// In en, this message translates to:
  /// **'Move'**
  String get homeEditMove;

  /// No description provided for @widgetPlatformsCollections.
  ///
  /// In en, this message translates to:
  /// **'{platforms, plural, one{1 platform} other{{platforms} platforms}} · {collections, plural, one{1 collection} other{{collections} collections}}'**
  String widgetPlatformsCollections(int platforms, int collections);

  /// No description provided for @widgetPickSomething.
  ///
  /// In en, this message translates to:
  /// **'Pick something to play'**
  String get widgetPickSomething;

  /// No description provided for @widgetGamesShowUpHere.
  ///
  /// In en, this message translates to:
  /// **'Games you play show up here.'**
  String get widgetGamesShowUpHere;

  /// No description provided for @widgetNothingPlayed.
  ///
  /// In en, this message translates to:
  /// **'Nothing played yet'**
  String get widgetNothingPlayed;

  /// No description provided for @widgetSaveConflicts.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 save conflict} other{{count} save conflicts}}'**
  String widgetSaveConflicts(int count);

  /// No description provided for @widgetWaitingToSync.
  ///
  /// In en, this message translates to:
  /// **'{count} waiting to sync'**
  String widgetWaitingToSync(int count);

  /// No description provided for @widgetSavesSynced.
  ///
  /// In en, this message translates to:
  /// **'Saves synced'**
  String get widgetSavesSynced;

  /// No description provided for @widgetRomm.
  ///
  /// In en, this message translates to:
  /// **'RomM'**
  String get widgetRomm;

  /// No description provided for @widgetRommVersion.
  ///
  /// In en, this message translates to:
  /// **'RomM {version}'**
  String widgetRommVersion(String version);

  /// when is "Today", "3 days ago" or a date.
  ///
  /// In en, this message translates to:
  /// **'{platform} · {when}'**
  String widgetPlatformWhen(String platform, String when);

  /// No description provided for @widgetDownloadsCount.
  ///
  /// In en, this message translates to:
  /// **'Downloads · {count}'**
  String widgetDownloadsCount(int count);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not change Home: {error}'**
  String homeErrorChange(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not undo: {error}'**
  String homeErrorUndo(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not zoom: {error}'**
  String homeErrorZoom(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not change scrolling: {error}'**
  String homeErrorScrolling(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not reset Home: {error}'**
  String homeErrorReset(String error);

  /// A tile's size in grid cells, width by height.
  ///
  /// In en, this message translates to:
  /// **'{width}×{height}'**
  String homeSize(int width, int height);

  /// No description provided for @homeEditDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get homeEditDone;

  /// No description provided for @homeEditAddTile.
  ///
  /// In en, this message translates to:
  /// **'Add tile'**
  String get homeEditAddTile;

  /// No description provided for @homeEditUndo.
  ///
  /// In en, this message translates to:
  /// **'Undo'**
  String get homeEditUndo;

  /// No description provided for @homeEditMoreRows.
  ///
  /// In en, this message translates to:
  /// **'More rows'**
  String get homeEditMoreRows;

  /// No description provided for @homeEditFewerRows.
  ///
  /// In en, this message translates to:
  /// **'Fewer rows'**
  String get homeEditFewerRows;

  /// No description provided for @homeEditPagesOn.
  ///
  /// In en, this message translates to:
  /// **'Pages: on'**
  String get homeEditPagesOn;

  /// No description provided for @homeEditPagesOff.
  ///
  /// In en, this message translates to:
  /// **'Pages: off'**
  String get homeEditPagesOff;

  /// No description provided for @homeEditReset.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get homeEditReset;

  /// No description provided for @homeResetTitle.
  ///
  /// In en, this message translates to:
  /// **'Reset Home?'**
  String get homeResetTitle;

  /// No description provided for @homeResetMessage.
  ///
  /// In en, this message translates to:
  /// **'Home goes back to how it started, built from your library as it is now. You can undo this.'**
  String get homeResetMessage;

  /// No description provided for @homeRows.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 row} other{{count} rows}}'**
  String homeRows(int count);

  /// No description provided for @homeEditHome.
  ///
  /// In en, this message translates to:
  /// **'Edit Home'**
  String get homeEditHome;

  /// No description provided for @homeRemoveTile.
  ///
  /// In en, this message translates to:
  /// **'Remove from Home'**
  String get homeRemoveTile;

  /// size is a tile size such as "2×1".
  ///
  /// In en, this message translates to:
  /// **'Make it {size}'**
  String homeMakeSize(String size);

  /// No description provided for @homeAddTileHere.
  ///
  /// In en, this message translates to:
  /// **'Add a tile here'**
  String get homeAddTileHere;

  /// No description provided for @homeDoneEditing.
  ///
  /// In en, this message translates to:
  /// **'Done editing'**
  String get homeDoneEditing;

  /// No description provided for @homeOnHome.
  ///
  /// In en, this message translates to:
  /// **'{tile} (on Home)'**
  String homeOnHome(String tile);

  /// No description provided for @homeAddTitle.
  ///
  /// In en, this message translates to:
  /// **'Add to Home'**
  String get homeAddTitle;

  /// No description provided for @homeSearchGames.
  ///
  /// In en, this message translates to:
  /// **'Search games'**
  String get homeSearchGames;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not list tiles: {error}'**
  String homeErrorListTiles(String error);

  /// No description provided for @homeAddGames.
  ///
  /// In en, this message translates to:
  /// **'Games'**
  String get homeAddGames;

  /// No description provided for @homeAddWidgets.
  ///
  /// In en, this message translates to:
  /// **'Widgets'**
  String get homeAddWidgets;

  /// No description provided for @homeAddSmartFolders.
  ///
  /// In en, this message translates to:
  /// **'Smart folders'**
  String get homeAddSmartFolders;

  /// No description provided for @homeAddCollections.
  ///
  /// In en, this message translates to:
  /// **'Collections'**
  String get homeAddCollections;

  /// No description provided for @homeAddATile.
  ///
  /// In en, this message translates to:
  /// **'Add a tile'**
  String get homeAddATile;

  /// No description provided for @homeZoom.
  ///
  /// In en, this message translates to:
  /// **'Zoom'**
  String get homeZoom;

  /// No description provided for @homeFewerLargerRows.
  ///
  /// In en, this message translates to:
  /// **'Fewer, larger rows'**
  String get homeFewerLargerRows;

  /// No description provided for @homeMoreSmallerRows.
  ///
  /// In en, this message translates to:
  /// **'More, smaller rows'**
  String get homeMoreSmallerRows;

  /// No description provided for @homePageMode.
  ///
  /// In en, this message translates to:
  /// **'Page Mode'**
  String get homePageMode;

  /// No description provided for @homeEmpty.
  ///
  /// In en, this message translates to:
  /// **'Home is empty'**
  String get homeEmpty;

  /// No description provided for @homeAddTiles.
  ///
  /// In en, this message translates to:
  /// **'Add tiles'**
  String get homeAddTiles;

  /// Library sync progress: items done of the total.
  ///
  /// In en, this message translates to:
  /// **'{done} / {total}'**
  String homeSyncProgress(int done, int total);

  /// No description provided for @menuLayout.
  ///
  /// In en, this message translates to:
  /// **'Layout'**
  String get menuLayout;

  /// No description provided for @libraryRefresh.
  ///
  /// In en, this message translates to:
  /// **'Refresh from RomM'**
  String get libraryRefresh;

  /// No description provided for @libraryEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Your library is empty'**
  String get libraryEmptyTitle;

  /// No description provided for @libraryEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Games appear here once RomM has them and the first sync has finished.'**
  String get libraryEmptyMessage;

  /// games is a count of games such as "24 games".
  ///
  /// In en, this message translates to:
  /// **'{games} on {platforms, plural, one{1 platform} other{{platforms} platforms}} · {installed} on this device'**
  String libraryHeaderCounts(String games, int platforms, int installed);

  /// No description provided for @libraryView.
  ///
  /// In en, this message translates to:
  /// **'View'**
  String get libraryView;

  /// No description provided for @menuSort.
  ///
  /// In en, this message translates to:
  /// **'Sort'**
  String get menuSort;

  /// No description provided for @menuSortBy.
  ///
  /// In en, this message translates to:
  /// **'Sort by'**
  String get menuSortBy;

  /// No description provided for @menuOrder.
  ///
  /// In en, this message translates to:
  /// **'Order'**
  String get menuOrder;

  /// No description provided for @menuFilter.
  ///
  /// In en, this message translates to:
  /// **'Filter'**
  String get menuFilter;

  /// No description provided for @filterInstalledOnly.
  ///
  /// In en, this message translates to:
  /// **'Installed only'**
  String get filterInstalledOnly;

  /// No description provided for @filterFavouritesOnly.
  ///
  /// In en, this message translates to:
  /// **'Favourites only'**
  String get filterFavouritesOnly;

  /// No description provided for @filterPlayed.
  ///
  /// In en, this message translates to:
  /// **'Played'**
  String get filterPlayed;

  /// No description provided for @filterAll.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get filterAll;

  /// No description provided for @menuLargerCovers.
  ///
  /// In en, this message translates to:
  /// **'Larger covers'**
  String get menuLargerCovers;

  /// No description provided for @menuSmallerCovers.
  ///
  /// In en, this message translates to:
  /// **'Smaller covers'**
  String get menuSmallerCovers;

  /// No description provided for @menuSpinDisc.
  ///
  /// In en, this message translates to:
  /// **'Spin the disc'**
  String get menuSpinDisc;

  /// No description provided for @gamesEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No games here'**
  String get gamesEmptyTitle;

  /// No description provided for @gamesEmptyFiltered.
  ///
  /// In en, this message translates to:
  /// **'Try turning off a filter in Sort & view.'**
  String get gamesEmptyFiltered;

  /// No description provided for @commonLoading.
  ///
  /// In en, this message translates to:
  /// **'Loading…'**
  String get commonLoading;

  /// The page's order: "Name, A to Z".
  ///
  /// In en, this message translates to:
  /// **'{sort}, {direction}'**
  String gamesSortSummary(String sort, String direction);

  /// In a summary line after the game count.
  ///
  /// In en, this message translates to:
  /// **'installed only'**
  String get gamesFilterInstalledOnly;

  /// In a summary line after the game count.
  ///
  /// In en, this message translates to:
  /// **'favourites only'**
  String get gamesFilterFavouritesOnly;

  /// In a summary line after the game count.
  ///
  /// In en, this message translates to:
  /// **'played'**
  String get gamesFilterPlayed;

  /// In a summary line after the game count.
  ///
  /// In en, this message translates to:
  /// **'never played'**
  String get gamesFilterNeverPlayed;

  /// No description provided for @gamesSortAndView.
  ///
  /// In en, this message translates to:
  /// **'Sort & view'**
  String get gamesSortAndView;

  /// No description provided for @gamesNextPlatform.
  ///
  /// In en, this message translates to:
  /// **'Next platform'**
  String get gamesNextPlatform;

  /// No description provided for @gamesPreviousPlatform.
  ///
  /// In en, this message translates to:
  /// **'Previous platform'**
  String get gamesPreviousPlatform;

  /// No description provided for @gameTabInfo.
  ///
  /// In en, this message translates to:
  /// **'Info'**
  String get gameTabInfo;

  /// No description provided for @gameTabSaves.
  ///
  /// In en, this message translates to:
  /// **'Saves'**
  String get gameTabSaves;

  /// No description provided for @gameTabActivity.
  ///
  /// In en, this message translates to:
  /// **'Activity'**
  String get gameTabActivity;

  /// No description provided for @gameTabMedia.
  ///
  /// In en, this message translates to:
  /// **'Media'**
  String get gameTabMedia;

  /// Screen reader, after a tab's name: open save conflicts on it.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{1 needs attention} other{{count} need attention}}'**
  String a11yTabAlerts(int count);

  /// Button hint: Confirm shows the focused tab.
  ///
  /// In en, this message translates to:
  /// **'Show'**
  String get hintShow;

  /// Button hint: Select opens the game page's tab menu.
  ///
  /// In en, this message translates to:
  /// **'Tabs'**
  String get hintTabs;

  /// No description provided for @gameOtherVersions.
  ///
  /// In en, this message translates to:
  /// **'Other versions'**
  String get gameOtherVersions;

  /// No description provided for @gameOtherVersionsMessage.
  ///
  /// In en, this message translates to:
  /// **'The same game in another region or revision on RomM.'**
  String get gameOtherVersionsMessage;

  /// No description provided for @gameSaveHistory.
  ///
  /// In en, this message translates to:
  /// **'Save history'**
  String get gameSaveHistory;

  /// No description provided for @gamePlayActivity.
  ///
  /// In en, this message translates to:
  /// **'Play activity'**
  String get gamePlayActivity;

  /// No description provided for @gameOtherVersionsMenu.
  ///
  /// In en, this message translates to:
  /// **'Other versions…'**
  String get gameOtherVersionsMenu;

  /// No description provided for @gameMenuShow.
  ///
  /// In en, this message translates to:
  /// **'Show'**
  String get gameMenuShow;

  /// No description provided for @gameMenuTab.
  ///
  /// In en, this message translates to:
  /// **'Tab'**
  String get gameMenuTab;

  /// No description provided for @gameMenuGame.
  ///
  /// In en, this message translates to:
  /// **'Game'**
  String get gameMenuGame;

  /// No description provided for @gameMoreOptions.
  ///
  /// In en, this message translates to:
  /// **'More options'**
  String get gameMoreOptions;

  /// An intl DateFormat pattern for a day and month without the year ("30 Nov").
  ///
  /// In en, this message translates to:
  /// **'d MMM'**
  String get formatDayMonthPattern;

  /// No description provided for @saveSlotMain.
  ///
  /// In en, this message translates to:
  /// **'Main save'**
  String get saveSlotMain;

  /// No description provided for @saveSlotHardcore.
  ///
  /// In en, this message translates to:
  /// **'Hardcore save'**
  String get saveSlotHardcore;

  /// No description provided for @saveOriginPlayedHere.
  ///
  /// In en, this message translates to:
  /// **'Played here'**
  String get saveOriginPlayedHere;

  /// No description provided for @saveOriginDownloaded.
  ///
  /// In en, this message translates to:
  /// **'From RomM'**
  String get saveOriginDownloaded;

  /// No description provided for @saveOriginFoundOnDisk.
  ///
  /// In en, this message translates to:
  /// **'Found on disk'**
  String get saveOriginFoundOnDisk;

  /// No description provided for @saveOriginRestored.
  ///
  /// In en, this message translates to:
  /// **'Restored'**
  String get saveOriginRestored;

  /// No description provided for @saveOriginImported.
  ///
  /// In en, this message translates to:
  /// **'Imported'**
  String get saveOriginImported;

  /// No description provided for @saveKeepPinned.
  ///
  /// In en, this message translates to:
  /// **'Pinned: always kept'**
  String get saveKeepPinned;

  /// No description provided for @saveKeepUnsynced.
  ///
  /// In en, this message translates to:
  /// **'Kept until it is on RomM'**
  String get saveKeepUnsynced;

  /// No description provided for @saveKeepConflict.
  ///
  /// In en, this message translates to:
  /// **'Kept while the conflict is open'**
  String get saveKeepConflict;

  /// No description provided for @saveKeepMayBeRemoved.
  ///
  /// In en, this message translates to:
  /// **'Older than the newest {count}: removed at the next sync unless pinned'**
  String saveKeepMayBeRemoved(int count);

  /// No description provided for @restoreBlockedRunning.
  ///
  /// In en, this message translates to:
  /// **'Quit the game first: it is running.'**
  String get restoreBlockedRunning;

  /// No description provided for @restoreBlockedNoSaveFolder.
  ///
  /// In en, this message translates to:
  /// **'RommDeck does not know where this game\'s emulator keeps saves.'**
  String get restoreBlockedNoSaveFolder;

  /// reason is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'RommDeck cannot read the save folder ({reason}).'**
  String restoreBlockedUnreadable(String reason);

  /// No description provided for @restoreBlockedOtherEmulator.
  ///
  /// In en, this message translates to:
  /// **'This save is from {versionEmulator}; the game now plays in {currentEmulator}, which cannot read it.'**
  String restoreBlockedOtherEmulator(
    String versionEmulator,
    String currentEmulator,
  );

  /// No description provided for @restoreBlockedConflictOpen.
  ///
  /// In en, this message translates to:
  /// **'A save conflict waits on this game. Answer it first.'**
  String get restoreBlockedConflictOpen;

  /// No description provided for @saveDeviceRomm.
  ///
  /// In en, this message translates to:
  /// **'RomM'**
  String get saveDeviceRomm;

  /// No description provided for @saveDeviceUnknown.
  ///
  /// In en, this message translates to:
  /// **'Unknown device'**
  String get saveDeviceUnknown;

  /// Play time on this device: "1 h 15 min here".
  ///
  /// In en, this message translates to:
  /// **'{duration} here'**
  String gamePlayedHere(String duration);

  /// No description provided for @gameNotPlayedHere.
  ///
  /// In en, this message translates to:
  /// **'Not played here'**
  String get gameNotPlayedHere;

  /// No description provided for @gamePlayedAllDevices.
  ///
  /// In en, this message translates to:
  /// **'{duration} on all devices'**
  String gamePlayedAllDevices(String duration);

  /// Separates the items of a list of names (genres, regions). Include any space after it.
  ///
  /// In en, this message translates to:
  /// **', '**
  String get infoListSeparator;

  /// No description provided for @infoGenres.
  ///
  /// In en, this message translates to:
  /// **'Genres'**
  String get infoGenres;

  /// No description provided for @infoDevelopers.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{Developer} other{Developers}}'**
  String infoDevelopers(int count);

  /// No description provided for @infoPublishers.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{Publisher} other{Publishers}}'**
  String infoPublishers(int count);

  /// No description provided for @infoCompanies.
  ///
  /// In en, this message translates to:
  /// **'Companies'**
  String get infoCompanies;

  /// No description provided for @infoReleased.
  ///
  /// In en, this message translates to:
  /// **'Released'**
  String get infoReleased;

  /// No description provided for @infoRegions.
  ///
  /// In en, this message translates to:
  /// **'Regions'**
  String get infoRegions;

  /// No description provided for @infoLanguages.
  ///
  /// In en, this message translates to:
  /// **'Languages'**
  String get infoLanguages;

  /// No description provided for @infoPlayers.
  ///
  /// In en, this message translates to:
  /// **'Players'**
  String get infoPlayers;

  /// No description provided for @infoRating.
  ///
  /// In en, this message translates to:
  /// **'Rating'**
  String get infoRating;

  /// No description provided for @infoRatingValue.
  ///
  /// In en, this message translates to:
  /// **'{rating} / 100'**
  String infoRatingValue(int rating);

  /// No description provided for @infoFile.
  ///
  /// In en, this message translates to:
  /// **'File'**
  String get infoFile;

  /// No description provided for @infoSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get infoSize;

  /// size is a file size such as "1.2 GB".
  ///
  /// In en, this message translates to:
  /// **'{size} in {files, plural, one{1 file} other{{files} files}}'**
  String infoSizeValue(String size, int files);

  /// No description provided for @infoEmulator.
  ///
  /// In en, this message translates to:
  /// **'Emulator'**
  String get infoEmulator;

  /// No description provided for @infoEmulatorNotInstalled.
  ///
  /// In en, this message translates to:
  /// **'{emulator} (not installed)'**
  String infoEmulatorNotInstalled(String emulator);

  /// No description provided for @infoLastPlayed.
  ///
  /// In en, this message translates to:
  /// **'Last played'**
  String get infoLastPlayed;

  /// No description provided for @infoAboutGame.
  ///
  /// In en, this message translates to:
  /// **'About {game}'**
  String infoAboutGame(String game);

  /// No description provided for @infoAbout.
  ///
  /// In en, this message translates to:
  /// **'About'**
  String get infoAbout;

  /// No description provided for @infoNoDescription.
  ///
  /// In en, this message translates to:
  /// **'No description on RomM yet.'**
  String get infoNoDescription;

  /// No description provided for @infoOtherVersions.
  ///
  /// In en, this message translates to:
  /// **'Other versions on RomM'**
  String get infoOtherVersions;

  /// No description provided for @mediaScreenshots.
  ///
  /// In en, this message translates to:
  /// **'Screenshots'**
  String get mediaScreenshots;

  /// No description provided for @mediaEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No media on RomM yet'**
  String get mediaEmptyTitle;

  /// No description provided for @mediaEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Screenshots and trailers appear here when RomM\'s metadata has them. The manual viewer comes in a later version.'**
  String get mediaEmptyMessage;

  /// No description provided for @mediaScreenshot.
  ///
  /// In en, this message translates to:
  /// **'Screenshot {number}'**
  String mediaScreenshot(int number);

  /// Button hint: Confirm opens the focused screenshot.
  ///
  /// In en, this message translates to:
  /// **'View'**
  String get hintView;

  /// No description provided for @mediaScreenshotOf.
  ///
  /// In en, this message translates to:
  /// **'Screenshot {number} of {count}'**
  String mediaScreenshotOf(int number, int count);

  /// No description provided for @commonPrevious.
  ///
  /// In en, this message translates to:
  /// **'Previous'**
  String get commonPrevious;

  /// No description provided for @commonNext.
  ///
  /// In en, this message translates to:
  /// **'Next'**
  String get commonNext;

  /// No description provided for @mediaTrailer.
  ///
  /// In en, this message translates to:
  /// **'Trailer'**
  String get mediaTrailer;

  /// No description provided for @mediaWatch.
  ///
  /// In en, this message translates to:
  /// **'Watch'**
  String get mediaWatch;

  /// No description provided for @mediaWatchTrailerOf.
  ///
  /// In en, this message translates to:
  /// **'Watch the trailer of {game}'**
  String mediaWatchTrailerOf(String game);

  /// No description provided for @mediaLinkCopiedNoBrowser.
  ///
  /// In en, this message translates to:
  /// **'Link copied: no browser answered'**
  String get mediaLinkCopiedNoBrowser;

  /// No description provided for @mediaCopyLink.
  ///
  /// In en, this message translates to:
  /// **'Copy the link'**
  String get mediaCopyLink;

  /// No description provided for @mediaLinkCopied.
  ///
  /// In en, this message translates to:
  /// **'Link copied'**
  String get mediaLinkCopied;

  /// No description provided for @savesErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not read the save history'**
  String get savesErrorTitle;

  /// No description provided for @savesFolderNoSupport.
  ///
  /// In en, this message translates to:
  /// **'RommDeck does not know where this game\'s emulator keeps saves, so they are not synced.'**
  String get savesFolderNoSupport;

  /// reason is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'RommDeck cannot read this game\'s save folder ({reason}). Its saves wait until it can.'**
  String savesFolderUnreadable(String reason);

  /// No description provided for @savesEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No saves yet'**
  String get savesEmptyTitle;

  /// No description provided for @savesEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Saves appear here after you play. Every version is kept on this device and synced with RomM.'**
  String get savesEmptyMessage;

  /// slot is a save slot's name such as "Main save".
  ///
  /// In en, this message translates to:
  /// **'{slot} changed here and on {device}. Choose which to keep; the other stays in the history.'**
  String savesConflictNotice(String slot, String device);

  /// The save slot the game plays now.
  ///
  /// In en, this message translates to:
  /// **'Playing'**
  String get savesPlaying;

  /// No description provided for @savesNotSyncedYet.
  ///
  /// In en, this message translates to:
  /// **'Not synced with RomM yet'**
  String get savesNotSyncedYet;

  /// when is a date and time.
  ///
  /// In en, this message translates to:
  /// **'Last synced {when}'**
  String savesLastSynced(String when);

  /// No description provided for @savesPlayedFor.
  ///
  /// In en, this message translates to:
  /// **'{duration} played'**
  String savesPlayedFor(String duration);

  /// No description provided for @savesCurrent.
  ///
  /// In en, this message translates to:
  /// **'Current'**
  String get savesCurrent;

  /// No description provided for @savesPinned.
  ///
  /// In en, this message translates to:
  /// **'Pinned'**
  String get savesPinned;

  /// No description provided for @savesWaiting.
  ///
  /// In en, this message translates to:
  /// **'Waiting'**
  String get savesWaiting;

  /// No description provided for @savesOnRomm.
  ///
  /// In en, this message translates to:
  /// **'On RomM'**
  String get savesOnRomm;

  /// when is a date and time.
  ///
  /// In en, this message translates to:
  /// **'Save from {when}'**
  String savesFrom(String when);

  /// No description provided for @savesVersionActions.
  ///
  /// In en, this message translates to:
  /// **'Restore, pin, export'**
  String get savesVersionActions;

  /// No description provided for @saveRestoreThis.
  ///
  /// In en, this message translates to:
  /// **'Restore this save'**
  String get saveRestoreThis;

  /// No description provided for @saveUnpin.
  ///
  /// In en, this message translates to:
  /// **'Unpin'**
  String get saveUnpin;

  /// No description provided for @savePin.
  ///
  /// In en, this message translates to:
  /// **'Pin: always keep it'**
  String get savePin;

  /// No description provided for @saveExport.
  ///
  /// In en, this message translates to:
  /// **'Export to a file…'**
  String get saveExport;

  /// when is a date and time.
  ///
  /// In en, this message translates to:
  /// **'Restore the save from {when}?'**
  String saveRestoreTitle(String when);

  /// No description provided for @saveRestoreMessage.
  ///
  /// In en, this message translates to:
  /// **'It becomes the save you play. RommDeck uploads it to RomM as a new version, so your other devices get it too. The save it replaces stays in this list: nothing is deleted.'**
  String get saveRestoreMessage;

  /// No description provided for @saveRestoreMessageOtherSlot.
  ///
  /// In en, this message translates to:
  /// **'It is copied into your main save and becomes the one you play. RommDeck uploads it to RomM as a new version, so your other devices get it too. The save it replaces stays in this list: nothing is deleted.'**
  String get saveRestoreMessageOtherSlot;

  /// No description provided for @saveRestore.
  ///
  /// In en, this message translates to:
  /// **'Restore'**
  String get saveRestore;

  /// No description provided for @saveRestoredSynced.
  ///
  /// In en, this message translates to:
  /// **'Save restored and uploaded to RomM'**
  String get saveRestoredSynced;

  /// No description provided for @saveRestoredWaiting.
  ///
  /// In en, this message translates to:
  /// **'Save restored. It uploads to RomM when RommDeck can reach it.'**
  String get saveRestoredWaiting;

  /// No description provided for @saveAlreadyCurrent.
  ///
  /// In en, this message translates to:
  /// **'That is already the current save'**
  String get saveAlreadyCurrent;

  /// No description provided for @saveNotRestored.
  ///
  /// In en, this message translates to:
  /// **'The save was not restored'**
  String get saveNotRestored;

  /// No description provided for @saveRestoredConflict.
  ///
  /// In en, this message translates to:
  /// **'Save restored here, but {device} changed it too'**
  String saveRestoredConflict(String device);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not restore the save: {error}'**
  String errorCouldNotRestore(String error);

  /// No description provided for @savePinnedHereOnly.
  ///
  /// In en, this message translates to:
  /// **'Pinned here. RomM could not pin it right now; pin it again later.'**
  String get savePinnedHereOnly;

  /// No description provided for @saveUnpinnedHereOnly.
  ///
  /// In en, this message translates to:
  /// **'Unpinned here. RomM could not unpin it right now.'**
  String get saveUnpinnedHereOnly;

  /// No description provided for @savePinned.
  ///
  /// In en, this message translates to:
  /// **'Pinned: this save is always kept'**
  String get savePinned;

  /// No description provided for @saveUnpinned.
  ///
  /// In en, this message translates to:
  /// **'Unpinned'**
  String get saveUnpinned;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not change the pin: {error}'**
  String errorCouldNotPin(String error);

  /// No description provided for @saveExportHere.
  ///
  /// In en, this message translates to:
  /// **'Export here'**
  String get saveExportHere;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not export the save: {error}'**
  String errorCouldNotExportSave(String error);

  /// No description provided for @errorNoSharedStorage.
  ///
  /// In en, this message translates to:
  /// **'shared storage is not available'**
  String get errorNoSharedStorage;

  /// No description provided for @saveExportedTo.
  ///
  /// In en, this message translates to:
  /// **'Save exported to {path}'**
  String saveExportedTo(String path);

  /// No description provided for @saveExported.
  ///
  /// In en, this message translates to:
  /// **'Save exported'**
  String get saveExported;

  /// No description provided for @saveExportedMessage.
  ///
  /// In en, this message translates to:
  /// **'A copy of this save is in the file below. RommDeck keeps its own copy in the save history.\n\n{path}'**
  String saveExportedMessage(String path);

  /// No description provided for @activityErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not read the play history'**
  String get activityErrorTitle;

  /// No description provided for @activityEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Not played on this device yet'**
  String get activityEmptyTitle;

  /// No description provided for @activityEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Play sessions are recorded here, and RomM adds up the time from every device.'**
  String get activityEmptyMessage;

  /// No description provided for @activityOnThisDevice.
  ///
  /// In en, this message translates to:
  /// **'On this device'**
  String get activityOnThisDevice;

  /// No description provided for @activityOnAllDevices.
  ///
  /// In en, this message translates to:
  /// **'On all devices'**
  String get activityOnAllDevices;

  /// No description provided for @activityNotKnownYet.
  ///
  /// In en, this message translates to:
  /// **'Not known yet'**
  String get activityNotKnownYet;

  /// No description provided for @activitySessionsHere.
  ///
  /// In en, this message translates to:
  /// **'Sessions here'**
  String get activitySessionsHere;

  /// No description provided for @activityLongestSession.
  ///
  /// In en, this message translates to:
  /// **'Longest session'**
  String get activityLongestSession;

  /// No description provided for @activitySessionsTitle.
  ///
  /// In en, this message translates to:
  /// **'Sessions on this device'**
  String get activitySessionsTitle;

  /// No description provided for @activityLatestOf.
  ///
  /// In en, this message translates to:
  /// **'latest {shown} of {count}'**
  String activityLatestOf(int shown, int count);

  /// No description provided for @activityThisWeek.
  ///
  /// In en, this message translates to:
  /// **'This week'**
  String get activityThisWeek;

  /// date is a day and month such as "30 Nov".
  ///
  /// In en, this message translates to:
  /// **'Week of {date}'**
  String activityWeekOf(String date);

  /// No description provided for @activityNotPlayed.
  ///
  /// In en, this message translates to:
  /// **'not played'**
  String get activityNotPlayed;

  /// total is a play time such as "3 h 50 min".
  ///
  /// In en, this message translates to:
  /// **'{weeks, plural, one{Play time per week, last week: {total} in all} other{Play time per week, last {weeks} weeks: {total} in all}}'**
  String activityGraphLabel(int weeks, String total);

  /// No description provided for @activityLastWeeks.
  ///
  /// In en, this message translates to:
  /// **'{weeks, plural, one{Last week} other{Last {weeks} weeks}}'**
  String activityLastWeeks(int weeks);

  /// No description provided for @activityNoPlay.
  ///
  /// In en, this message translates to:
  /// **'No play'**
  String get activityNoPlay;

  /// No description provided for @activityInAll.
  ///
  /// In en, this message translates to:
  /// **'{duration} in all'**
  String activityInAll(String duration);

  /// week is "This week" or "Week of 30 Nov"; value is a play time or "not played".
  ///
  /// In en, this message translates to:
  /// **'{week}: {value}'**
  String activityWeekValue(String week, String value);

  /// Under this week's bar in the weekly graph.
  ///
  /// In en, this message translates to:
  /// **'Now'**
  String get activityNow;

  /// when is a date and time.
  ///
  /// In en, this message translates to:
  /// **'Played {duration} on {when}'**
  String activitySessionLabel(String duration, String when);

  /// No description provided for @activityNotSentYet.
  ///
  /// In en, this message translates to:
  /// **'Not sent yet'**
  String get activityNotSentYet;

  /// No description provided for @storageInternal.
  ///
  /// In en, this message translates to:
  /// **'Internal storage'**
  String get storageInternal;

  /// No description provided for @storageSdCard.
  ///
  /// In en, this message translates to:
  /// **'SD card'**
  String get storageSdCard;

  /// No description provided for @freeSpaceUninstallOne.
  ///
  /// In en, this message translates to:
  /// **'Uninstall {game}?'**
  String freeSpaceUninstallOne(String game);

  /// No description provided for @freeSpaceUninstallMany.
  ///
  /// In en, this message translates to:
  /// **'Uninstall {count} games?'**
  String freeSpaceUninstallMany(int count);

  /// size is a file size such as "1.2 GB".
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{This frees {size} on this device. Saves stay in the vault and on RomM, and you can download it again at any time.} other{This frees {size} on this device. Saves stay in the vault and on RomM, and you can download them again at any time.}}'**
  String freeSpaceUninstallMessage(int count, String size);

  /// No description provided for @freeSpaceUninstall.
  ///
  /// In en, this message translates to:
  /// **'Uninstall'**
  String get freeSpaceUninstall;

  /// No description provided for @freeSpaceFreed.
  ///
  /// In en, this message translates to:
  /// **'Freed {size}'**
  String freeSpaceFreed(String size);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'{game}: {error}'**
  String freeSpaceGameFailed(String game, String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not uninstall: {error}'**
  String errorCouldNotUninstall(String error);

  /// No description provided for @freeSpaceIntro.
  ///
  /// In en, this message translates to:
  /// **'Games you have not played for longest come first. Saves stay in the vault and on RomM.'**
  String get freeSpaceIntro;

  /// folder is "Internal storage", "SD card" or a path.
  ///
  /// In en, this message translates to:
  /// **'{folder}: {size} free'**
  String freeSpaceRootFree(String folder, String size);

  /// No description provided for @freeSpaceEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing installed'**
  String get freeSpaceEmptyTitle;

  /// No description provided for @freeSpaceEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Games you download appear here.'**
  String get freeSpaceEmptyMessage;

  /// when is "today", "3 days ago" or "on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'Last played {when}'**
  String freeSpaceLastPlayed(String when);

  /// when is "today", "3 days ago" or "on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'Never played · installed {when}'**
  String freeSpaceNeverPlayedInstalled(String when);

  /// Button hint: Confirm unselects the game, so it stays installed.
  ///
  /// In en, this message translates to:
  /// **'Keep'**
  String get freeSpaceKeep;

  /// No description provided for @freeSpaceSelectHint.
  ///
  /// In en, this message translates to:
  /// **'Select the games to remove from this device.'**
  String get freeSpaceSelectHint;

  /// No description provided for @freeSpaceSelected.
  ///
  /// In en, this message translates to:
  /// **'{count} selected · frees {size}'**
  String freeSpaceSelected(int count, String size);

  /// No description provided for @freeSpaceSelectNone.
  ///
  /// In en, this message translates to:
  /// **'Select none'**
  String get freeSpaceSelectNone;

  /// No description provided for @freeSpaceUninstalling.
  ///
  /// In en, this message translates to:
  /// **'Uninstalling…'**
  String get freeSpaceUninstalling;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not move the download: {error}'**
  String errorCouldNotMoveDownload(String error);

  /// No description provided for @downloadsQueue.
  ///
  /// In en, this message translates to:
  /// **'Queue'**
  String get downloadsQueue;

  /// No description provided for @downloadsStorage.
  ///
  /// In en, this message translates to:
  /// **'Storage'**
  String get downloadsStorage;

  /// No description provided for @downloadsPauseAll.
  ///
  /// In en, this message translates to:
  /// **'Pause all'**
  String get downloadsPauseAll;

  /// No description provided for @downloadsResumeAll.
  ///
  /// In en, this message translates to:
  /// **'Resume all'**
  String get downloadsResumeAll;

  /// No description provided for @downloadsSpace.
  ///
  /// In en, this message translates to:
  /// **'Space'**
  String get downloadsSpace;

  /// No description provided for @downloadsEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'Games you download from your library appear here.'**
  String get downloadsEmptyMessage;

  /// No description provided for @downloadsBrowse.
  ///
  /// In en, this message translates to:
  /// **'Browse the library'**
  String get downloadsBrowse;

  /// No description provided for @downloadsUpNext.
  ///
  /// In en, this message translates to:
  /// **'Up next'**
  String get downloadsUpNext;

  /// No description provided for @downloadsReorderNote.
  ///
  /// In en, this message translates to:
  /// **'Pick one up with its handle to change the order.'**
  String get downloadsReorderNote;

  /// No description provided for @downloadsFoundInPlace.
  ///
  /// In en, this message translates to:
  /// **'Found in place'**
  String get downloadsFoundInPlace;

  /// No description provided for @downloadsFoundInPlaceNote.
  ///
  /// In en, this message translates to:
  /// **'Games RommDeck found outside its folders'**
  String get downloadsFoundInPlaceNote;

  /// No description provided for @downloadsNoFolderTitle.
  ///
  /// In en, this message translates to:
  /// **'No library folder yet'**
  String get downloadsNoFolderTitle;

  /// No description provided for @downloadsNoFolderMessage.
  ///
  /// In en, this message translates to:
  /// **'Your first download creates one.'**
  String get downloadsNoFolderMessage;

  /// No description provided for @downloadsCountDownloading.
  ///
  /// In en, this message translates to:
  /// **'{count} downloading'**
  String downloadsCountDownloading(int count);

  /// No description provided for @downloadsCountWaiting.
  ///
  /// In en, this message translates to:
  /// **'{count} waiting'**
  String downloadsCountWaiting(int count);

  /// No description provided for @downloadsCountFailed.
  ///
  /// In en, this message translates to:
  /// **'{count} failed'**
  String downloadsCountFailed(int count);

  /// No description provided for @downloadsToGo.
  ///
  /// In en, this message translates to:
  /// **'{size} to go'**
  String downloadsToGo(String size);

  /// No description provided for @downloadsOpenGame.
  ///
  /// In en, this message translates to:
  /// **'Open {game}'**
  String downloadsOpenGame(String game);

  /// stage is "Downloading", "Checking files" or "Unpacking"; received and total are file sizes.
  ///
  /// In en, this message translates to:
  /// **'{stage} · {received} of {total}'**
  String downloadsStageProgress(String stage, String received, String total);

  /// time is "12 min", "1 h 05 min" or "Less than a minute".
  ///
  /// In en, this message translates to:
  /// **'{time} left'**
  String downloadsTimeLeft(String time);

  /// No description provided for @downloadsCancelGame.
  ///
  /// In en, this message translates to:
  /// **'Cancel {game}'**
  String downloadsCancelGame(String game);

  /// No description provided for @downloadsPausedAt.
  ///
  /// In en, this message translates to:
  /// **'Paused at {percent}% · {size}'**
  String downloadsPausedAt(int percent, String size);

  /// No description provided for @downloadsWaitingSize.
  ///
  /// In en, this message translates to:
  /// **'Waiting · {size}'**
  String downloadsWaitingSize(String size);

  /// No description provided for @downloadsPlaceGame.
  ///
  /// In en, this message translates to:
  /// **'Place {game}'**
  String downloadsPlaceGame(String game);

  /// No description provided for @downloadsMoveGame.
  ///
  /// In en, this message translates to:
  /// **'Move {game}'**
  String downloadsMoveGame(String game);

  /// Button hint: Confirm puts the picked-up download in its new place.
  ///
  /// In en, this message translates to:
  /// **'Place'**
  String get downloadsPlace;

  /// No description provided for @downloadsRetryGame.
  ///
  /// In en, this message translates to:
  /// **'Retry {game}'**
  String downloadsRetryGame(String game);

  /// No description provided for @downloadsRemoveGame.
  ///
  /// In en, this message translates to:
  /// **'Remove {game}'**
  String downloadsRemoveGame(String game);

  /// No description provided for @downloadsUsedIn.
  ///
  /// In en, this message translates to:
  /// **'{size} in {count, plural, one{1 game} other{{count} games}}'**
  String downloadsUsedIn(String size, int count);

  /// No description provided for @downloadsFree.
  ///
  /// In en, this message translates to:
  /// **'{size} free'**
  String downloadsFree(String size);

  /// No description provided for @downloadsNoGamesHere.
  ///
  /// In en, this message translates to:
  /// **'No games installed here yet.'**
  String get downloadsNoGamesHere;

  /// No description provided for @downloadsShowAll.
  ///
  /// In en, this message translates to:
  /// **'Show all {count}'**
  String downloadsShowAll(int count);

  /// No description provided for @downloadsRootUsage.
  ///
  /// In en, this message translates to:
  /// **'{used} used by games · {free} free'**
  String downloadsRootUsage(String used, String free);

  /// when is "today", "3 days ago" or "on 11 Nov 2026".
  ///
  /// In en, this message translates to:
  /// **'Played {when}'**
  String downloadsPlayedWhen(String when);

  /// No description provided for @searchPlatform.
  ///
  /// In en, this message translates to:
  /// **'Platform'**
  String get searchPlatform;

  /// No description provided for @searchAllPlatforms.
  ///
  /// In en, this message translates to:
  /// **'All platforms'**
  String get searchAllPlatforms;

  /// No description provided for @searchClearFilters.
  ///
  /// In en, this message translates to:
  /// **'Clear filters'**
  String get searchClearFilters;

  /// No description provided for @searchRecent.
  ///
  /// In en, this message translates to:
  /// **'Recent searches'**
  String get searchRecent;

  /// No description provided for @searchClearRecent.
  ///
  /// In en, this message translates to:
  /// **'Clear recent searches'**
  String get searchClearRecent;

  /// No description provided for @searchFiltersOn.
  ///
  /// In en, this message translates to:
  /// **'Filters on'**
  String get searchFiltersOn;

  /// No description provided for @searchFilters.
  ///
  /// In en, this message translates to:
  /// **'Filters'**
  String get searchFilters;

  /// No description provided for @searchHint.
  ///
  /// In en, this message translates to:
  /// **'Games, platforms, collections'**
  String get searchHint;

  /// No description provided for @searchEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Search your library'**
  String get searchEmptyTitle;

  /// The search syntax: quotes and the minus sign work the same in every language.
  ///
  /// In en, this message translates to:
  /// **'Type part of a name. Words match the start of words: \"sup mar\" finds Super Mario. Use \"quotes\" for a phrase and -word to leave games out.'**
  String get searchEmptyMessage;

  /// No description provided for @searchFailed.
  ///
  /// In en, this message translates to:
  /// **'Search failed'**
  String get searchFailed;

  /// No description provided for @searchNothingMatches.
  ///
  /// In en, this message translates to:
  /// **'Nothing matches \"{text}\"'**
  String searchNothingMatches(String text);

  /// No description provided for @searchNothingFiltered.
  ///
  /// In en, this message translates to:
  /// **'Filters are on: try clearing them (Select).'**
  String get searchNothingFiltered;

  /// No description provided for @searchNothingHint.
  ///
  /// In en, this message translates to:
  /// **'Check the spelling, or try fewer words.'**
  String get searchNothingHint;

  /// No description provided for @searchNoGamesFiltered.
  ///
  /// In en, this message translates to:
  /// **'No games match \"{text}\" with these filters (Select changes them).'**
  String searchNoGamesFiltered(String text);

  /// No description provided for @searchNoGames.
  ///
  /// In en, this message translates to:
  /// **'No games match \"{text}\".'**
  String searchNoGames(String text);

  /// No description provided for @oskClose.
  ///
  /// In en, this message translates to:
  /// **'Close keyboard'**
  String get oskClose;

  /// No description provided for @oskDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get oskDelete;

  /// No description provided for @oskSpace.
  ///
  /// In en, this message translates to:
  /// **'Space'**
  String get oskSpace;

  /// No description provided for @oskShift.
  ///
  /// In en, this message translates to:
  /// **'Shift'**
  String get oskShift;

  /// No description provided for @oskCapsLock.
  ///
  /// In en, this message translates to:
  /// **'Caps lock'**
  String get oskCapsLock;

  /// No description provided for @oskSymbols.
  ///
  /// In en, this message translates to:
  /// **'Symbols'**
  String get oskSymbols;

  /// No description provided for @oskLetters.
  ///
  /// In en, this message translates to:
  /// **'Letters'**
  String get oskLetters;

  /// No description provided for @oskDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get oskDone;

  /// No description provided for @oskCursorHint.
  ///
  /// In en, this message translates to:
  /// **'LB / RB move the cursor'**
  String get oskCursorHint;

  /// Screen reader: the keyboard's text field when it has no name.
  ///
  /// In en, this message translates to:
  /// **'Text'**
  String get oskField;

  /// No description provided for @oskHiddenCharacters.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{empty} one{1 hidden character} other{{count} hidden characters}}'**
  String oskHiddenCharacters(int count);

  /// The Shift key's cap when off: lower-case letters of this language's script.
  ///
  /// In en, this message translates to:
  /// **'abc'**
  String get oskKeyLower;

  /// The Shift key's cap when on for one letter.
  ///
  /// In en, this message translates to:
  /// **'Abc'**
  String get oskKeyShifted;

  /// The Shift key's cap with caps lock, and the key back to the letters from the symbols.
  ///
  /// In en, this message translates to:
  /// **'ABC'**
  String get oskKeyCaps;

  /// The key to the symbols page.
  ///
  /// In en, this message translates to:
  /// **'#+='**
  String get oskKeySymbols;

  /// The space bar's cap.
  ///
  /// In en, this message translates to:
  /// **'space'**
  String get oskKeySpace;

  /// No description provided for @serverClipboardEmpty.
  ///
  /// In en, this message translates to:
  /// **'The clipboard has no text to paste.'**
  String get serverClipboardEmpty;

  /// No description provided for @serverTypeAddress.
  ///
  /// In en, this message translates to:
  /// **'Type the address of your RomM server.'**
  String get serverTypeAddress;

  /// No description provided for @serverTooOld.
  ///
  /// In en, this message translates to:
  /// **'RomM {version} is too old. RommDeck needs RomM 5.4 or newer.'**
  String serverTooOld(String version);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not reach {url}. Check the address, and that the server is running and this device is on its network.\n{error}'**
  String serverUnreachable(String url, String error);

  /// No description provided for @serverTitle.
  ///
  /// In en, this message translates to:
  /// **'Your RomM server'**
  String get serverTitle;

  /// No description provided for @serverIntro.
  ///
  /// In en, this message translates to:
  /// **'Type the address you use to open RomM in a browser, or paste it.'**
  String get serverIntro;

  /// An example address in the address field. Keep it a web address.
  ///
  /// In en, this message translates to:
  /// **'https://romm.example.com'**
  String get serverHint;

  /// No description provided for @serverAddress.
  ///
  /// In en, this message translates to:
  /// **'Server address'**
  String get serverAddress;

  /// No description provided for @serverAnswered.
  ///
  /// In en, this message translates to:
  /// **'RomM {version} answered.'**
  String serverAnswered(String version);

  /// No description provided for @serverPaste.
  ///
  /// In en, this message translates to:
  /// **'Paste'**
  String get serverPaste;

  /// No description provided for @commonContinue.
  ///
  /// In en, this message translates to:
  /// **'Continue'**
  String get commonContinue;

  /// No description provided for @pairConnectedAs.
  ///
  /// In en, this message translates to:
  /// **'Connected to RomM as {user}'**
  String pairConnectedAs(String user);

  /// No description provided for @pairPasteToken.
  ///
  /// In en, this message translates to:
  /// **'Paste a client API token from RomM.'**
  String get pairPasteToken;

  /// No description provided for @pairConnected.
  ///
  /// In en, this message translates to:
  /// **'Connected to RomM'**
  String get pairConnected;

  /// No description provided for @pairTokenRefused.
  ///
  /// In en, this message translates to:
  /// **'RomM did not accept that token.'**
  String get pairTokenRefused;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'RomM did not accept that token: {error}'**
  String pairTokenRefusedDetail(String error);

  /// No description provided for @pairAskingCode.
  ///
  /// In en, this message translates to:
  /// **'Asking RomM for a code…'**
  String get pairAskingCode;

  /// No description provided for @pairWaiting.
  ///
  /// In en, this message translates to:
  /// **'Waiting for approval'**
  String get pairWaiting;

  /// time is minutes and seconds, "4:59".
  ///
  /// In en, this message translates to:
  /// **'Waiting for approval · code expires in {time}'**
  String pairWaitingExpires(String time);

  /// No description provided for @pairApproved.
  ///
  /// In en, this message translates to:
  /// **'Approved. Signed in as {user}'**
  String pairApproved(String user);

  /// No description provided for @pairDenied.
  ///
  /// In en, this message translates to:
  /// **'The request was denied in RomM.'**
  String get pairDenied;

  /// No description provided for @pairExpired.
  ///
  /// In en, this message translates to:
  /// **'This code expired.'**
  String get pairExpired;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Pairing failed: {error}'**
  String pairFailed(String error);

  /// No description provided for @pairCancelled.
  ///
  /// In en, this message translates to:
  /// **'Pairing cancelled.'**
  String get pairCancelled;

  /// No description provided for @pairQrCode.
  ///
  /// In en, this message translates to:
  /// **'Pairing QR code'**
  String get pairQrCode;

  /// No description provided for @pairScanOrOpen.
  ///
  /// In en, this message translates to:
  /// **'Scan with your phone, or open'**
  String get pairScanOrOpen;

  /// No description provided for @pairEnterCode.
  ///
  /// In en, this message translates to:
  /// **'and enter this code'**
  String get pairEnterCode;

  /// No description provided for @pairTitle.
  ///
  /// In en, this message translates to:
  /// **'Pair with RomM'**
  String get pairTitle;

  /// No description provided for @pairIntro.
  ///
  /// In en, this message translates to:
  /// **'Approve RommDeck from a phone or computer that is signed in to RomM.'**
  String get pairIntro;

  /// No description provided for @pairIntroVersion.
  ///
  /// In en, this message translates to:
  /// **'Approve RommDeck from a phone or computer that is signed in to RomM (RomM {version}).'**
  String pairIntroVersion(String version);

  /// No description provided for @pairUseToken.
  ///
  /// In en, this message translates to:
  /// **'Use a token instead'**
  String get pairUseToken;

  /// No description provided for @pairGetNewCode.
  ///
  /// In en, this message translates to:
  /// **'Get a new code'**
  String get pairGetNewCode;

  /// No description provided for @pairNewCode.
  ///
  /// In en, this message translates to:
  /// **'New code'**
  String get pairNewCode;

  /// No description provided for @pairTokenTitle.
  ///
  /// In en, this message translates to:
  /// **'Use a token'**
  String get pairTokenTitle;

  /// No description provided for @pairTokenIntro.
  ///
  /// In en, this message translates to:
  /// **'In RomM, open your profile, create a client API token, and paste it here.'**
  String get pairTokenIntro;

  /// What a RomM token starts with. Not translated.
  ///
  /// In en, this message translates to:
  /// **'rmm_…'**
  String get pairTokenHint;

  /// No description provided for @pairTokenLabel.
  ///
  /// In en, this message translates to:
  /// **'API token'**
  String get pairTokenLabel;

  /// No description provided for @pairWithCode.
  ///
  /// In en, this message translates to:
  /// **'Pair with a code'**
  String get pairWithCode;

  /// No description provided for @pairConnect.
  ///
  /// In en, this message translates to:
  /// **'Connect'**
  String get pairConnect;

  /// No description provided for @rootProblemEmpty.
  ///
  /// In en, this message translates to:
  /// **'Choose a folder.'**
  String get rootProblemEmpty;

  /// No description provided for @rootProblemHidden.
  ///
  /// In en, this message translates to:
  /// **'Emulators can\'t open games in this folder: Android keeps it private to one app. Choose a folder in shared storage, such as /storage/emulated/0/RommDeck/Library.'**
  String get rootProblemHidden;

  /// No description provided for @rootProblemNeedsAccess.
  ///
  /// In en, this message translates to:
  /// **'RommDeck needs \"All files access\" to keep games in shared storage, where your emulators can open them.'**
  String get rootProblemNeedsAccess;

  /// No description provided for @rootProblemNotAFolder.
  ///
  /// In en, this message translates to:
  /// **'Something that is not a folder is already at that path.'**
  String get rootProblemNotAFolder;

  /// No description provided for @rootProblemNotWritableAndroid.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can\'t write to this folder. Check that the storage is mounted and that RommDeck has all-files access.'**
  String get rootProblemNotWritableAndroid;

  /// No description provided for @rootProblemNotWritable.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can\'t write to this folder. Choose one you own.'**
  String get rootProblemNotWritable;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not check the folder: {error}'**
  String libraryStepCheckFailed(String error);

  /// No description provided for @libraryStepUseThisFolder.
  ///
  /// In en, this message translates to:
  /// **'Use this folder'**
  String get libraryStepUseThisFolder;

  /// No description provided for @libraryStepAnotherFolder.
  ///
  /// In en, this message translates to:
  /// **'Another folder'**
  String get libraryStepAnotherFolder;

  /// No description provided for @libraryStepTypePath.
  ///
  /// In en, this message translates to:
  /// **'Type the folder\'s full path, for example on an SD card: /storage/1234-ABCD/Games. It must be in shared storage, where emulators can open games.'**
  String get libraryStepTypePath;

  /// The start of an Android path. Not translated.
  ///
  /// In en, this message translates to:
  /// **'/storage/…'**
  String get libraryStepPathHint;

  /// No description provided for @libraryStepCheck.
  ///
  /// In en, this message translates to:
  /// **'Check'**
  String get libraryStepCheck;

  /// No description provided for @libraryStepIsDefault.
  ///
  /// In en, this message translates to:
  /// **'New downloads go here now'**
  String get libraryStepIsDefault;

  /// No description provided for @libraryStepCreates.
  ///
  /// In en, this message translates to:
  /// **'RommDeck creates it'**
  String get libraryStepCreates;

  /// No description provided for @libraryStepGood.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can write here, and your emulators can open games from here.'**
  String get libraryStepGood;

  /// No description provided for @libraryStepLowSpace.
  ///
  /// In en, this message translates to:
  /// **'Little space is left on this drive: big games may not fit.'**
  String get libraryStepLowSpace;

  /// No description provided for @libraryStepTitle.
  ///
  /// In en, this message translates to:
  /// **'Where should games go?'**
  String get libraryStepTitle;

  /// No description provided for @libraryStepIntroAndroid.
  ///
  /// In en, this message translates to:
  /// **'RommDeck keeps downloaded games in shared storage, so your emulators can open them. You can add folders on an SD card later in Settings.'**
  String get libraryStepIntroAndroid;

  /// No description provided for @libraryStepIntro.
  ///
  /// In en, this message translates to:
  /// **'Games download into this folder. You can add more folders later in Settings.'**
  String get libraryStepIntro;

  /// No description provided for @libraryStepTypeOther.
  ///
  /// In en, this message translates to:
  /// **'Type another folder…'**
  String get libraryStepTypeOther;

  /// No description provided for @libraryStepChooseOther.
  ///
  /// In en, this message translates to:
  /// **'Choose another folder…'**
  String get libraryStepChooseOther;

  /// No description provided for @libraryStepAllowAccess.
  ///
  /// In en, this message translates to:
  /// **'Allow access'**
  String get libraryStepAllowAccess;

  /// No description provided for @libraryStepUseForNew.
  ///
  /// In en, this message translates to:
  /// **'Use for new downloads'**
  String get libraryStepUseForNew;

  /// No description provided for @emulatorsUseProgram.
  ///
  /// In en, this message translates to:
  /// **'Use this program'**
  String get emulatorsUseProgram;

  /// The file dialog's filter for programs.
  ///
  /// In en, this message translates to:
  /// **'Programs'**
  String get emulatorsPrograms;

  /// No description provided for @emulatorsLocated.
  ///
  /// In en, this message translates to:
  /// **'{emulator} set to {path}'**
  String emulatorsLocated(String emulator, String path);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not use that file: {error}'**
  String emulatorsLocateFailed(String error);

  /// No description provided for @emulatorsTitle.
  ///
  /// In en, this message translates to:
  /// **'Your emulators'**
  String get emulatorsTitle;

  /// No description provided for @emulatorsNoneFound.
  ///
  /// In en, this message translates to:
  /// **'RommDeck found no emulators yet. Install one (RetroArch plays most systems), then Rescan.'**
  String get emulatorsNoneFound;

  /// No description provided for @emulatorsFound.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{RommDeck found one player. It picks the right one for each game; you can change that per platform later.} other{RommDeck found {count} players. It picks the right one for each game; you can change that per platform later.}}'**
  String emulatorsFound(int count);

  /// No description provided for @emulatorsNotFound.
  ///
  /// In en, this message translates to:
  /// **'Not found: {names}'**
  String emulatorsNotFound(String names);

  /// No description provided for @emulatorsRescan.
  ///
  /// In en, this message translates to:
  /// **'Rescan'**
  String get emulatorsRescan;

  /// No description provided for @emulatorsLocate.
  ///
  /// In en, this message translates to:
  /// **'Locate {emulator}…'**
  String emulatorsLocate(String emulator);

  /// No description provided for @retroarchShared.
  ///
  /// In en, this message translates to:
  /// **'RetroArch keeps saves where RommDeck can sync them'**
  String get retroarchShared;

  /// No description provided for @retroarchSavesTo.
  ///
  /// In en, this message translates to:
  /// **'RetroArch saves to {path}'**
  String retroarchSavesTo(String path);

  /// No description provided for @retroarchConfirmed.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can read it, so your saves will sync.'**
  String get retroarchConfirmed;

  /// No description provided for @retroarchPrivate.
  ///
  /// In en, this message translates to:
  /// **'RetroArch keeps saves where other apps can\'t read them'**
  String get retroarchPrivate;

  /// No description provided for @retroarchPrivateBody.
  ///
  /// In en, this message translates to:
  /// **'They are in {path}, which Android keeps private to RetroArch, so RommDeck can\'t sync them.'**
  String retroarchPrivateBody(String path);

  /// No description provided for @retroarchUnreadable.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can\'t read RetroArch\'s save folder'**
  String get retroarchUnreadable;

  /// No description provided for @retroarchUnknown.
  ///
  /// In en, this message translates to:
  /// **'Where does RetroArch keep saves?'**
  String get retroarchUnknown;

  /// No description provided for @retroarchUnknownBody.
  ///
  /// In en, this message translates to:
  /// **'RommDeck can\'t read RetroArch\'s settings, so it can\'t tell. Newer RetroArch builds keep saves in Android/data, where other apps can\'t read them.'**
  String get retroarchUnknownBody;

  /// A numbered step.
  ///
  /// In en, this message translates to:
  /// **'{number}.'**
  String retroarchStepNumber(int number);

  /// No description provided for @retroarchStep1.
  ///
  /// In en, this message translates to:
  /// **'Open RetroArch.'**
  String get retroarchStep1;

  /// The RetroArch menu path is in RetroArch's own language: keep its English names unless RetroArch translates them.
  ///
  /// In en, this message translates to:
  /// **'Settings → Directory → Save Files: choose {path}.'**
  String retroarchStep2(String path);

  /// No description provided for @retroarchStep3.
  ///
  /// In en, this message translates to:
  /// **'Settings → Directory → Save States: choose {path}.'**
  String retroarchStep3(String path);

  /// button is the name of the "I've set it" button.
  ///
  /// In en, this message translates to:
  /// **'Come back here and choose \"{button}\".'**
  String retroarchStep4(String button);

  /// No description provided for @retroarchCheckAgain.
  ///
  /// In en, this message translates to:
  /// **'Check again'**
  String get retroarchCheckAgain;

  /// No description provided for @retroarchIveSetIt.
  ///
  /// In en, this message translates to:
  /// **'I\'ve set it'**
  String get retroarchIveSetIt;

  /// No description provided for @firstSyncReadyTitle.
  ///
  /// In en, this message translates to:
  /// **'Your library is ready'**
  String get firstSyncReadyTitle;

  /// No description provided for @firstSyncTitle.
  ///
  /// In en, this message translates to:
  /// **'Getting your library'**
  String get firstSyncTitle;

  /// No description provided for @firstSyncReadyIntro.
  ///
  /// In en, this message translates to:
  /// **'Everything on your RomM server is on this device\'s list. Games download when you play them.'**
  String get firstSyncReadyIntro;

  /// No description provided for @firstSyncIntro.
  ///
  /// In en, this message translates to:
  /// **'RommDeck is reading your RomM library. It keeps going in the background if you open Home now.'**
  String get firstSyncIntro;

  /// No description provided for @firstSyncDone.
  ///
  /// In en, this message translates to:
  /// **'Library synced'**
  String get firstSyncDone;

  /// No description provided for @firstSyncStarting.
  ///
  /// In en, this message translates to:
  /// **'Starting…'**
  String get firstSyncStarting;

  /// what is a platform's name or a part of the library, as RomM's sync reports it.
  ///
  /// In en, this message translates to:
  /// **'Syncing {what}'**
  String firstSyncSyncing(String what);

  /// No description provided for @firstSyncProgress.
  ///
  /// In en, this message translates to:
  /// **'{done} of {total} games'**
  String firstSyncProgress(int done, int total);

  /// No description provided for @firstSyncOffline.
  ///
  /// In en, this message translates to:
  /// **'RomM is not answering. RommDeck keeps trying; Home works with what has arrived.'**
  String get firstSyncOffline;

  /// No description provided for @firstSyncOpenHome.
  ///
  /// In en, this message translates to:
  /// **'Open Home'**
  String get firstSyncOpenHome;

  /// No description provided for @renameTitle.
  ///
  /// In en, this message translates to:
  /// **'Rename this device'**
  String get renameTitle;

  /// No description provided for @renameMessage.
  ///
  /// In en, this message translates to:
  /// **'RomM shows this name in its list of devices, and on saves made here.'**
  String get renameMessage;

  /// No description provided for @renameLabel.
  ///
  /// In en, this message translates to:
  /// **'Device name'**
  String get renameLabel;

  /// An example device name.
  ///
  /// In en, this message translates to:
  /// **'Living room PC'**
  String get renameHint;

  /// No description provided for @renameConfirm.
  ///
  /// In en, this message translates to:
  /// **'Rename'**
  String get renameConfirm;

  /// No description provided for @renameDone.
  ///
  /// In en, this message translates to:
  /// **'Renamed to {name} here and in RomM'**
  String renameDone(String name);

  /// No description provided for @renameHereOnly.
  ///
  /// In en, this message translates to:
  /// **'Saved on this device. RomM gets the new name when this device pairs.'**
  String get renameHereOnly;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Saved on this device. RomM could not be told ({error}); it gets the new name the next time this device pairs.'**
  String renameHereOnlyDetail(String error);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not rename this device: {error}'**
  String errorCouldNotRename(String error);

  /// No description provided for @optionLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get optionLight;

  /// No description provided for @optionDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get optionDark;

  /// No description provided for @optionAlways.
  ///
  /// In en, this message translates to:
  /// **'Always'**
  String get optionAlways;

  /// No description provided for @optionContextual.
  ///
  /// In en, this message translates to:
  /// **'Contextual'**
  String get optionContextual;

  /// The language choice that follows the device's own language setting.
  ///
  /// In en, this message translates to:
  /// **'Device language'**
  String get languageSystem;

  /// No description provided for @settingsTheme.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get settingsTheme;

  /// No description provided for @settingsAccent.
  ///
  /// In en, this message translates to:
  /// **'Accent'**
  String get settingsAccent;

  /// No description provided for @settingsAccentNote.
  ///
  /// In en, this message translates to:
  /// **'Borrow the accent colours of another theme.'**
  String get settingsAccentNote;

  /// No description provided for @settingsMotionSpeed.
  ///
  /// In en, this message translates to:
  /// **'Motion speed'**
  String get settingsMotionSpeed;

  /// An animation speed multiplier: "1.5×".
  ///
  /// In en, this message translates to:
  /// **'{speed}×'**
  String settingsSpeedValue(String speed);

  /// No description provided for @settingsReduceMotionNote.
  ///
  /// In en, this message translates to:
  /// **'Keeps only fades. System follows your device setting.'**
  String get settingsReduceMotionNote;

  /// No description provided for @settingsPerformanceEngaged.
  ///
  /// In en, this message translates to:
  /// **'On: this device could not keep up with glass.'**
  String get settingsPerformanceEngaged;

  /// No description provided for @settingsPerformanceAuto.
  ///
  /// In en, this message translates to:
  /// **'Glass, until this device cannot keep up.'**
  String get settingsPerformanceAuto;

  /// No description provided for @settingsPerformanceOn.
  ///
  /// In en, this message translates to:
  /// **'Solid panels instead of glass.'**
  String get settingsPerformanceOn;

  /// No description provided for @settingsPerformanceOff.
  ///
  /// In en, this message translates to:
  /// **'Always glass.'**
  String get settingsPerformanceOff;

  /// No description provided for @settingsButtonHints.
  ///
  /// In en, this message translates to:
  /// **'Button hints'**
  String get settingsButtonHints;

  /// No description provided for @settingsNintendoLayout.
  ///
  /// In en, this message translates to:
  /// **'Nintendo layout'**
  String get settingsNintendoLayout;

  /// No description provided for @settingsNintendoLayoutNote.
  ///
  /// In en, this message translates to:
  /// **'Swaps A with B and X with Y.'**
  String get settingsNintendoLayoutNote;

  /// theme is a theme's name, such as "Frost".
  ///
  /// In en, this message translates to:
  /// **'{theme} theme'**
  String settingsThemeLabel(String theme);

  /// Button hint: the focused theme is the one in use.
  ///
  /// In en, this message translates to:
  /// **'Chosen'**
  String get hintChosen;

  /// name is a theme's name, or "Theme" for the theme's own accent.
  ///
  /// In en, this message translates to:
  /// **'{name} accent'**
  String settingsAccentLabel(String name);

  /// The accent choice that keeps the theme's own accent.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get settingsAccentOwn;

  /// No description provided for @welcomeTitle.
  ///
  /// In en, this message translates to:
  /// **'Welcome to RommDeck'**
  String get welcomeTitle;

  /// No description provided for @welcomeIntro.
  ///
  /// In en, this message translates to:
  /// **'Play your RomM library on this device. Your saves, play time and favourites follow you everywhere you play.'**
  String get welcomeIntro;

  /// No description provided for @settingsLanguage.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get settingsLanguage;

  /// No description provided for @settingsLanguageNote.
  ///
  /// In en, this message translates to:
  /// **'More languages come with community translations.'**
  String get settingsLanguageNote;

  /// No description provided for @welcomeGetStarted.
  ///
  /// In en, this message translates to:
  /// **'Get started'**
  String get welcomeGetStarted;

  /// No description provided for @settingsServerAndAccount.
  ///
  /// In en, this message translates to:
  /// **'Server and account'**
  String get settingsServerAndAccount;

  /// No description provided for @settingsServer.
  ///
  /// In en, this message translates to:
  /// **'Server'**
  String get settingsServer;

  /// No description provided for @settingsNotConnected.
  ///
  /// In en, this message translates to:
  /// **'Not connected'**
  String get settingsNotConnected;

  /// No description provided for @settingsRommVersion.
  ///
  /// In en, this message translates to:
  /// **'RomM version'**
  String get settingsRommVersion;

  /// No description provided for @settingsSignedInAs.
  ///
  /// In en, this message translates to:
  /// **'Signed in as'**
  String get settingsSignedInAs;

  /// No description provided for @settingsConnection.
  ///
  /// In en, this message translates to:
  /// **'Connection'**
  String get settingsConnection;

  /// No description provided for @settingsOnline.
  ///
  /// In en, this message translates to:
  /// **'Online'**
  String get settingsOnline;

  /// No description provided for @settingsChangeServer.
  ///
  /// In en, this message translates to:
  /// **'Change server…'**
  String get settingsChangeServer;

  /// No description provided for @settingsLibraryFolders.
  ///
  /// In en, this message translates to:
  /// **'Library folders'**
  String get settingsLibraryFolders;

  /// No description provided for @settingsChooseDownloadFolder.
  ///
  /// In en, this message translates to:
  /// **'Choose where new downloads go…'**
  String get settingsChooseDownloadFolder;

  /// No description provided for @settingsAddFolder.
  ///
  /// In en, this message translates to:
  /// **'Add a folder'**
  String get settingsAddFolder;

  /// No description provided for @settingsEmulators.
  ///
  /// In en, this message translates to:
  /// **'Emulators'**
  String get settingsEmulators;

  /// No description provided for @settingsEmulatorsFound.
  ///
  /// In en, this message translates to:
  /// **'{count} found'**
  String settingsEmulatorsFound(int count);

  /// No description provided for @settingsEmulatorSetup.
  ///
  /// In en, this message translates to:
  /// **'Emulator setup…'**
  String get settingsEmulatorSetup;

  /// No description provided for @settingsEmulatorsRescanned.
  ///
  /// In en, this message translates to:
  /// **'Emulators rescanned'**
  String get settingsEmulatorsRescanned;

  /// No description provided for @settingsAppearance.
  ///
  /// In en, this message translates to:
  /// **'Appearance'**
  String get settingsAppearance;

  /// No description provided for @settingsSound.
  ///
  /// In en, this message translates to:
  /// **'Sound and music'**
  String get settingsSound;

  /// No description provided for @settingsAboutRommDeck.
  ///
  /// In en, this message translates to:
  /// **'About RommDeck'**
  String get settingsAboutRommDeck;

  /// No description provided for @settingsVersion.
  ///
  /// In en, this message translates to:
  /// **'Version'**
  String get settingsVersion;

  /// No description provided for @settingsMode.
  ///
  /// In en, this message translates to:
  /// **'Mode'**
  String get settingsMode;

  /// No description provided for @settingsModeDemo.
  ///
  /// In en, this message translates to:
  /// **'Demo library'**
  String get settingsModeDemo;

  /// No description provided for @settingsModeConnected.
  ///
  /// In en, this message translates to:
  /// **'Connected to RomM'**
  String get settingsModeConnected;

  /// No description provided for @settingsLicence.
  ///
  /// In en, this message translates to:
  /// **'Licence'**
  String get settingsLicence;

  /// The licence's name. Not translated.
  ///
  /// In en, this message translates to:
  /// **'GPL-3.0'**
  String get settingsLicenceValue;

  /// No description provided for @settingsBuiltWith.
  ///
  /// In en, this message translates to:
  /// **'Built with'**
  String get settingsBuiltWith;

  /// No description provided for @settingsBuiltWithValue.
  ///
  /// In en, this message translates to:
  /// **'Rust and Flutter'**
  String get settingsBuiltWithValue;

  /// No description provided for @settingsExportDiagnostics.
  ///
  /// In en, this message translates to:
  /// **'Export diagnostics'**
  String get settingsExportDiagnostics;

  /// No description provided for @settingsExportDiagnosticsNote.
  ///
  /// In en, this message translates to:
  /// **'Saves a zip of RommDeck\'s logs and setup for a bug report. It holds no tokens and no server address.'**
  String get settingsExportDiagnosticsNote;

  /// No description provided for @settingsShowFrameTimes.
  ///
  /// In en, this message translates to:
  /// **'Show frame times'**
  String get settingsShowFrameTimes;

  /// No description provided for @settingsShowFrameTimesNote.
  ///
  /// In en, this message translates to:
  /// **'For measuring smoothness: each page\'s frame times on screen, and a line per page in the log. Until RommDeck restarts.'**
  String get settingsShowFrameTimesNote;

  /// No description provided for @settingsSaveHere.
  ///
  /// In en, this message translates to:
  /// **'Save here'**
  String get settingsSaveHere;

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not export diagnostics: {error}'**
  String errorCouldNotExportDiagnostics(String error);

  /// No description provided for @settingsDiagnosticsSavedTo.
  ///
  /// In en, this message translates to:
  /// **'Diagnostics saved to {path}'**
  String settingsDiagnosticsSavedTo(String path);

  /// No description provided for @settingsDiagnosticsSaved.
  ///
  /// In en, this message translates to:
  /// **'Diagnostics saved'**
  String get settingsDiagnosticsSaved;

  /// No description provided for @settingsDiagnosticsSavedMessage.
  ///
  /// In en, this message translates to:
  /// **'Attach this file to your bug report. It holds RommDeck\'s logs and setup, without tokens or your server\'s address.\n\n{path}'**
  String settingsDiagnosticsSavedMessage(String path);

  /// No description provided for @settingsAddRootTitle.
  ///
  /// In en, this message translates to:
  /// **'Add a library folder'**
  String get settingsAddRootTitle;

  /// No description provided for @settingsAddRootMessage.
  ///
  /// In en, this message translates to:
  /// **'Games can be downloaded to any folder you add. Type its full path.'**
  String get settingsAddRootMessage;

  /// An example folder path.
  ///
  /// In en, this message translates to:
  /// **'/path/to/games'**
  String get settingsAddRootHint;

  /// No description provided for @settingsAdd.
  ///
  /// In en, this message translates to:
  /// **'Add'**
  String get settingsAdd;

  /// No description provided for @settingsAdded.
  ///
  /// In en, this message translates to:
  /// **'Added {path}'**
  String settingsAdded(String path);

  /// error is a technical error, shown as it is.
  ///
  /// In en, this message translates to:
  /// **'Could not add the folder: {error}'**
  String errorCouldNotAddFolder(String error);

  /// No description provided for @settingsNotInstalled.
  ///
  /// In en, this message translates to:
  /// **'Not installed'**
  String get settingsNotInstalled;

  /// No description provided for @settingsNewDownloadsGoTo.
  ///
  /// In en, this message translates to:
  /// **'New downloads go to {path}'**
  String settingsNewDownloadsGoTo(String path);

  /// No description provided for @settingsUseInstead.
  ///
  /// In en, this message translates to:
  /// **'Use {path} instead'**
  String settingsUseInstead(String path);

  /// No description provided for @soundInterface.
  ///
  /// In en, this message translates to:
  /// **'Interface sounds'**
  String get soundInterface;

  /// No description provided for @soundInterfaceNote.
  ///
  /// In en, this message translates to:
  /// **'Soft clicks, chimes and swishes as you move around, open things and finish downloads. Off on a new install.'**
  String get soundInterfaceNote;

  /// No description provided for @soundVolume.
  ///
  /// In en, this message translates to:
  /// **'Volume'**
  String get soundVolume;

  /// No description provided for @soundTryIt.
  ///
  /// In en, this message translates to:
  /// **'Try it'**
  String get soundTryIt;

  /// No description provided for @soundTryItNote.
  ///
  /// In en, this message translates to:
  /// **'Plays the sound of a finished download.'**
  String get soundTryItNote;

  /// No description provided for @soundPlayASound.
  ///
  /// In en, this message translates to:
  /// **'Play a sound'**
  String get soundPlayASound;

  /// No description provided for @soundMusicNote.
  ///
  /// In en, this message translates to:
  /// **'Music comes with theme packs.'**
  String get soundMusicNote;

  /// No description provided for @benchmarkTitle.
  ///
  /// In en, this message translates to:
  /// **'Use performance mode?'**
  String get benchmarkTitle;

  /// No description provided for @benchmarkMessage.
  ///
  /// In en, this message translates to:
  /// **'Glass effects ran slower than this screen refreshes. Performance mode draws solid panels instead, so everything stays smooth. You can change this in Settings, Appearance.'**
  String get benchmarkMessage;

  /// No description provided for @benchmarkKeepGlass.
  ///
  /// In en, this message translates to:
  /// **'Keep glass'**
  String get benchmarkKeepGlass;

  /// No description provided for @benchmarkUsePerformance.
  ///
  /// In en, this message translates to:
  /// **'Use performance mode'**
  String get benchmarkUsePerformance;

  /// No description provided for @benchmarkGettingReady.
  ///
  /// In en, this message translates to:
  /// **'Getting RommDeck ready for this screen'**
  String get benchmarkGettingReady;

  /// No description provided for @frameTimesWaiting.
  ///
  /// In en, this message translates to:
  /// **'Frame times: waiting for frames'**
  String get frameTimesWaiting;

  /// The frame-time readout (a measuring tool). page is a page's log key; hz the refresh rate; budget milliseconds per frame.
  ///
  /// In en, this message translates to:
  /// **'{page} · {hz} Hz · budget {budget} ms'**
  String frameTimesHeader(String page, String hz, String budget);

  /// The frame-time readout, aligned in a monospace font: keep "now" padded to the width of "page". p50/p99 are percentiles in milliseconds.
  ///
  /// In en, this message translates to:
  /// **'now   p50 {p50}  p99 {p99} ms  ({frames})'**
  String frameTimesNow(String p50, String p99, int frames);

  /// The frame-time readout, aligned with the line above. over is the share of frames over budget.
  ///
  /// In en, this message translates to:
  /// **'page  p50 {p50}  p99 {p99} ms  {over}% over'**
  String frameTimesPage(String p50, String p99, String over);

  /// The frame-time readout: build and raster times at the 99th percentile, and the worst frame, in milliseconds.
  ///
  /// In en, this message translates to:
  /// **'build {build}  raster {raster}  worst {worst}'**
  String frameTimesDetail(String build, String raster, String worst);

  /// No description provided for @frameTimesTargetMet.
  ///
  /// In en, this message translates to:
  /// **'60 fps ✓'**
  String get frameTimesTargetMet;

  /// No description provided for @frameTimesTargetMissed.
  ///
  /// In en, this message translates to:
  /// **'60 fps ✗'**
  String get frameTimesTargetMissed;

  /// No description provided for @frameTimesLabel.
  ///
  /// In en, this message translates to:
  /// **'Frame times'**
  String get frameTimesLabel;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
