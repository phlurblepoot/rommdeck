/// Build-time switches.
///
/// `--dart-define=ROMMDECK_DEMO=false` starts against the real core instead of
/// the built-in demo library. Demo mode stays the default until the real
/// backend is wired up.
const bool kDemoMode = bool.fromEnvironment(
  'ROMMDECK_DEMO',
  defaultValue: true,
);

/// Page size for `libraryPage` requests.
const int kLibraryPageSize = 48;
