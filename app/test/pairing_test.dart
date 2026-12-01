import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';
import 'package:rommdeck/core/providers.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

Future<void> _toServerStep(WidgetTester tester) async {
  expect(find.text('Welcome to RommDeck'), findsOneWidget);
  await tapText(tester, 'Get started');
  expect(find.text('Your RomM server'), findsOneWidget);
}

Future<void> _submitServer(WidgetTester tester, String url) async {
  await tester.enterText(find.byType(TextField), url);
  await tapText(tester, 'Continue');
}

void main() {
  testWidgets(
    'pairs with a QR code: check, start, poll until approved, then the '
    'library step',
    (tester) async {
      final bridge = FakeBridge(paired: false);
      final container = await pumpApp(tester, bridge);

      await _toServerStep(tester);
      await _submitServer(tester, 'romm.local:8080/');

      // The address is normalised before it goes to the core.
      expect(bridge.calls, contains('pairCheckServer https://romm.local:8080'));
      expect(bridge.calls, contains('pairStart https://romm.local:8080'));

      // QR code of the verification URL plus the code in large type.
      expect(find.text('Pair with RomM', findRichText: true), findsOneWidget);
      expect(find.text('RDCK-2026'), findsOneWidget);
      final qr = tester.widget<QrImageView>(find.byType(QrImageView));
      expect(qr, isNotNull);
      expect(
        find.text('https://romm.local:8080/pair/device?user_code=RDCK2026'),
        findsOneWidget,
      );

      // Polls every intervalSecs (2 s); the fake approves on the third poll.
      await settle(tester, const Duration(milliseconds: 2100));
      expect(bridge.polls, 1);
      expect(find.textContaining('Waiting for approval'), findsOneWidget);
      await settle(tester, const Duration(seconds: 4));
      expect(bridge.polls, 3);
      await settle(tester);

      expect(container.read(statusProvider).paired, isTrue);
      expect(find.text('Connected to RomM as player1'), findsOneWidget);
      // A first run goes on to the library folder (not Home yet).
      expect(find.text('Where should games go?'), findsOneWidget);
      expect(find.text('RECENTLY PLAYED'), findsNothing);
      // Approval is not a cancel.
      expect(bridge.calls, isNot(contains('pairCancel')));
    },
  );

  testWidgets('a denied request offers a new code', (tester) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.denied()],
    );
    await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');
    await settle(tester, const Duration(milliseconds: 2100));

    expect(find.text('The request was denied in RomM.'), findsOneWidget);
    // Polling stops.
    await settle(tester, const Duration(seconds: 4));
    expect(bridge.polls, 1);

    await tapText(tester, 'Get a new code');
    expect(bridge.calls.where((c) => c.startsWith('pairStart')).length, 2);
  });

  testWidgets('an expired code says so', (tester) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.pending(), PairState.expired()],
    );
    await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');
    await settle(tester, const Duration(milliseconds: 4200));
    expect(find.text('This code expired.'), findsOneWidget);
    expect(find.text('Get a new code'), findsWidgets);
  });

  testWidgets('Cancel stops polling in the core and goes back to the address', (
    tester,
  ) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.pending()],
    );
    await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');
    await settle(tester, const Duration(milliseconds: 2100));
    expect(bridge.polls, 1);

    await tapText(tester, 'Cancel');
    expect(bridge.calls, contains('pairCancel'));
    expect(find.text('Your RomM server'), findsOneWidget);
    // No poll after the cancel.
    await settle(tester, const Duration(seconds: 5));
    expect(bridge.polls, 1);
  });

  testWidgets('Back (B) on the code cancels the pairing too', (tester) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.pending()],
    );
    await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');
    expect(find.text('RDCK-2026'), findsOneWidget);
    // The hint says what Back does here.
    expect(find.text('Cancel'), findsWidgets);
    await press(tester, LogicalKeyboardKey.escape);
    expect(bridge.calls, contains('pairCancel'));
    expect(find.text('Your RomM server'), findsOneWidget);
    await settle(tester, const Duration(seconds: 3));
    expect(bridge.polls, 0);
  });

  testWidgets('"Use a token instead" pairs with a pasted token', (
    tester,
  ) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.pending()],
    );
    final container = await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');

    await tapText(tester, 'Use a token instead');
    expect(find.text('Use a token'), findsOneWidget);
    // Leaving the code stops it.
    expect(bridge.calls, contains('pairCancel'));
    await tester.enterText(find.byType(TextField), 'rmm_secret');
    await tapText(tester, 'Connect');

    expect(container.read(statusProvider).paired, isTrue);
    expect(find.text('Where should games go?'), findsOneWidget);
  });

  testWidgets('pairing again after signing out goes straight to Home', (
    tester,
  ) async {
    final bridge = FakeBridge(paired: false, approveOnPoll: 1)
      // The wizard finished on an earlier run.
      ..onboardingDone = true;
    await pumpApp(tester, bridge);
    await _toServerStep(tester);
    await _submitServer(tester, 'https://romm.example');
    await settle(tester, const Duration(milliseconds: 2500));
    expect(find.text('RECENTLY PLAYED'), findsOneWidget); // Home's widget
  });

  testWidgets('onboarding works from the keyboard alone', (tester) async {
    final bridge = FakeBridge(
      paired: false,
      pollScript: const [PairState.pending()],
    );
    await pumpApp(tester, bridge);
    // "Get started" has focus.
    await press(tester, LogicalKeyboardKey.enter);
    expect(find.text('Your RomM server'), findsOneWidget);
    // The address field has focus. Type the address (only demo builds pre-fill
    // it), then Down → Continue.
    await tester.enterText(find.byType(TextField), 'https://romm.example');
    await tester.pump();
    await press(tester, LogicalKeyboardKey.arrowDown);
    await press(tester, LogicalKeyboardKey.arrowRight);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.calls, contains('pairStart https://romm.example'));
    // Back returns to the server step (and cancels the code).
    await press(tester, LogicalKeyboardKey.escape);
    expect(find.text('Your RomM server'), findsOneWidget);
    expect(bridge.calls, contains('pairCancel'));
  });
}
