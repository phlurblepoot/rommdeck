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

/// `--dart-define=ROMMDECK_INPUT_MODE=controller` pins text entry to the
/// on-screen keyboard (or `keyboard` / `pointer` to the field), whatever
/// input arrives: for screenshots under Xvfb, where only a keyboard can
/// drive the app. Unset in normal builds.
const String kInputModeOverride = String.fromEnvironment('ROMMDECK_INPUT_MODE');
