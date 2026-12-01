import 'dart:io' show Platform;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'app/app.dart';
import 'core/config.dart';
import 'core/providers.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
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
  runApp(
    ProviderScope(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        initialStatusProvider.overrideWithValue(status),
      ],
      child: const RommDeckApp(),
    ),
  );
}
