import 'dart:io' show Platform;

/// Build-time switches.
///
/// `--dart-define=ROMMDECK_DEMO=true` starts the built-in demo library instead
/// of the real core (UI development and screenshots). Real mode is the default.
const bool kDemoMode = bool.fromEnvironment(
  'ROMMDECK_DEMO',
  defaultValue: false,
);

/// Page size for `libraryPage` requests.
const int kLibraryPageSize = 48;

/// `--dart-define=ROMMDECK_TEXT_SCALE=2` (or, on desktop, the environment
/// variable of that name) draws text at that scale whatever the OS says:
/// screenshots and checks of large text (05 §5.10). Unset in normal use,
/// where the OS's text size applies.
final double? kTextScaleOverride = double.tryParse(
  const bool.hasEnvironment('ROMMDECK_TEXT_SCALE')
      ? const String.fromEnvironment('ROMMDECK_TEXT_SCALE')
      : (Platform.environment['ROMMDECK_TEXT_SCALE'] ?? ''),
);

/// The largest text scale RommDeck lays out for (05 §5.10): the OS's text
/// size is followed up to here. Fixed-size elements (tile captions, the
/// tab bar) clamp lower and show the whole text to screen readers.
const double kMaxTextScale = 2.0;

/// The largest text scale of captions on fixed-size art: tile captions,
/// Home's widget cards, the carousel's caption. Their focusable carries
/// the whole text for screen readers.
const double kCaptionTextScale = 1.5;

/// The largest text scale of the shell's bars (the status bar, the tab bar
/// and the button hints), which keep their height.
const double kChromeTextScale = 1.5;

/// `--dart-define=ROMMDECK_INPUT_MODE=controller` pins text entry to the
/// on-screen keyboard (or `keyboard` / `pointer` to the field), whatever
/// input arrives: for screenshots under Xvfb, where only a keyboard can
/// drive the app. Unset in normal builds.
const String kInputModeOverride = String.fromEnvironment('ROMMDECK_INPUT_MODE');
