import 'dart:io' show Platform;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'app/app.dart';
import 'core/config.dart';
import 'core/providers.dart';
import 'src/rust/frb_generated.dart';
import 'theme/appearance.dart';
import 'widgets/glass.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  _registerLicences();
  await RustLib.init();
  final support = await getApplicationSupportDirectory();
  String libraryBase;
  try {
    libraryBase = (await getApplicationDocumentsDirectory()).path;
  } on MissingPlatformDirectoryException {
    libraryBase =
        support.path; // headless/minimal desktops have no Documents folder
  }
  final bridge = RustBridge();
  final status = await bridge.start(
    StartConfig(
      dataDir: support.path,
      // Desktop only: on Android the core installs into shared storage,
      // because this folder is app-private there and emulators cannot read it.
      defaultLibraryDir: [
        libraryBase,
        'RommDeck',
        'Library',
      ].join(Platform.pathSeparator),
      demoMode: kDemoMode,
    ),
  );
  // Preferences and tokens before the first frame, so the app opens in the
  // user's theme (and restores the Nintendo button layout).
  final (appearance, _) = await (
    Appearance.load(bridge),
    GlassShader.load(),
  ).wait;
  runApp(
    ProviderScope(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        initialStatusProvider.overrideWithValue(status),
        initialAppearanceProvider.overrideWithValue(appearance),
      ],
      child: const RommDeckApp(),
    ),
  );
}

/// The bundled fonts (SIL OFL 1.1) and icons (MIT) on the licence page.
void _registerLicences() {
  const fonts = {
    'Sora': 'assets/fonts/sora/OFL.txt',
    'Atkinson Hyperlegible': 'assets/fonts/atkinson-hyperlegible/OFL.txt',
    'Fredoka': 'assets/fonts/fredoka/OFL.txt',
    'Figtree': 'assets/fonts/figtree/OFL.txt',
    'Unbounded': 'assets/fonts/unbounded/OFL.txt',
    'Plus Jakarta Sans': 'assets/fonts/plus-jakarta-sans/OFL.txt',
    'Tabler Icons': 'assets/icons/tabler/LICENSE',
  };
  LicenseRegistry.addLicense(() async* {
    for (final MapEntry(key: name, value: asset) in fonts.entries) {
      yield LicenseEntryWithLineBreaks([
        name,
      ], await rootBundle.loadString(asset));
    }
  });
}
