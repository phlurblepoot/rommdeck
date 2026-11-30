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
