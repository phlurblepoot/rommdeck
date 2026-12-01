import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show Locale;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/app.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/l10n/l10n.dart';
import 'package:rommdeck/theme/appearance.dart';

import 'fakes/fake_bridge.dart';

/// The English messages, for labels the tests look for.
final en = lookupAppLocalizations(const Locale('en'));

/// Pumps the whole app against [bridge] at a handheld-like size.
Future<ProviderContainer> pumpApp(
  WidgetTester tester,
  FakeBridge bridge, {
  FakePlatformServices? platform,
  Size size = const Size(1280, 800),
  List overrides = const [],
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final container = ProviderContainer(
    overrides: [
      bridgeProvider.overrideWithValue(bridge),
      initialStatusProvider.overrideWithValue(bridge.statusNow),
      initialAppearanceProvider.overrideWithValue(bridge.appearanceNow),
      platformServicesProvider.overrideWithValue(
        platform ?? FakePlatformServices(),
      ),
      ...overrides,
    ],
    retry: (_, _) => null,
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(container: container, child: const RommDeckApp()),
  );
  await settle(tester);
  return container;
}

/// Lets futures resolve and animations finish without waiting on timers
/// (the clock and toasts keep periodic timers alive, so pumpAndSettle with a
/// bounded number of frames is used instead).
Future<void> settle(
  WidgetTester tester, [
  Duration total = const Duration(seconds: 1),
]) async {
  const step = Duration(milliseconds: 50);
  for (var t = Duration.zero; t < total; t += step) {
    await tester.pump(step);
  }
}

Future<void> press(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyEvent(key);
  await settle(tester);
}

/// Taps a labelled control. A focused control is drawn twice (in place and
/// raised above its neighbours), so the first match may sit under the raised
/// copy; either copy handles the tap.
Future<void> tapText(WidgetTester tester, String text) async {
  await tester.tap(find.text(text).first, warnIfMissed: false);
  await settle(tester);
}
