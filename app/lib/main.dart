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

/// The bundled fonts (SIL OFL 1.1) and icon sets (MIT, ISC, Apache-2.0) on
/// the licence page. Read only when the page opens.
void _registerLicences() {
  const fonts = {
    'Sora': 'assets/fonts/sora/OFL.txt',
    'Atkinson Hyperlegible': 'assets/fonts/atkinson-hyperlegible/OFL.txt',
    'Fredoka': 'assets/fonts/fredoka/OFL.txt',
    'Figtree': 'assets/fonts/figtree/OFL.txt',
    'Unbounded': 'assets/fonts/unbounded/OFL.txt',
    'Plus Jakarta Sans': 'assets/fonts/plus-jakarta-sans/OFL.txt',
    'Lexend': 'assets/fonts/lexend/OFL.txt',
    'Inclusive Sans': 'assets/fonts/inclusive-sans/OFL.txt',
    'Fraunces': 'assets/fonts/fraunces/OFL.txt',
    'Instrument Sans': 'assets/fonts/instrument-sans/OFL.txt',
    'Bungee': 'assets/fonts/bungee/OFL.txt',
    'Chivo': 'assets/fonts/chivo/OFL.txt',
    'VT323': 'assets/fonts/vt323/OFL.txt',
    'IBM Plex Sans': 'assets/fonts/ibm-plex-sans/OFL.txt',
    'Young Serif': 'assets/fonts/young-serif/OFL.txt',
    'Karla': 'assets/fonts/karla/OFL.txt',
    'Orbitron': 'assets/fonts/orbitron/OFL.txt',
    'Exo 2': 'assets/fonts/exo-2/OFL.txt',
    'Baloo 2': 'assets/fonts/baloo-2/OFL.txt',
    'Mulish': 'assets/fonts/mulish/OFL.txt',
    'Coiny': 'assets/fonts/coiny/OFL.txt',
    'Quicksand': 'assets/fonts/quicksand/OFL.txt',
    'Space Grotesk': 'assets/fonts/space-grotesk/OFL.txt',
    'Geist': 'assets/fonts/geist/OFL.txt',
    'Lilita One': 'assets/fonts/lilita-one/OFL.txt',
    'Rubik': 'assets/fonts/rubik/OFL.txt',
    'Tabler Icons': 'assets/icons/tabler/LICENSE',
    'Lucide': 'assets/icons/lucide/LICENSE',
    'Phosphor Icons': 'assets/icons/phosphor-bold/LICENSE',
    'Iconoir': 'assets/icons/iconoir/LICENSE',
    'Remix Icon': 'assets/icons/remix-line/LICENSE',
    'Pixelarticons': 'assets/icons/pixelarticons/LICENSE',
    'Ionicons': 'assets/icons/ionicons/LICENSE',
    'Bootstrap Icons': 'assets/icons/bootstrap/LICENSE',
    'MingCute Icon': 'assets/icons/mingcute-line/LICENSE',
    'Carbon Icons': 'assets/icons/carbon/LICENSE',
  };
  LicenseRegistry.addLicense(() async* {
    for (final MapEntry(key: name, value: asset) in fonts.entries) {
      yield LicenseEntryWithLineBreaks([
        name,
      ], await rootBundle.loadString(asset));
    }
  });
}
