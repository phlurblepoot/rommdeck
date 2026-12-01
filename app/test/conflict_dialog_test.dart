import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/l10n/l10n.dart';
import 'package:rommdeck/nav/input.dart';
import 'package:rommdeck/nav/nav_widgets.dart';
import 'package:rommdeck/theme/theme.dart';
import 'package:rommdeck/widgets/conflict_dialog.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// Pumps a bare app and opens the conflict dialog; returns the pending answer.
Future<(NavController, Future<ConflictChoiceDto?>)> _open(
  WidgetTester tester,
  ConflictInfo conflict,
) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final nav = NavController();
  late BuildContext appContext;
  await tester.pumpWidget(
    MaterialApp(
      theme: buildTheme(FakeBridge().tokensFor(dark: false)),
      localizationsDelegates: kLocalizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      builder: (context, child) => NavRoot(
        controller: nav,
        child: NavKeyboardListener(child: child!),
      ),
      home: Builder(
        builder: (context) {
          appContext = context;
          return const SizedBox.expand();
        },
      ),
    ),
  );
  final answer = showConflictDialog(appContext, conflict);
  await settle(tester);
  return (nav, answer);
}

void main() {
  testWidgets(
    'before a launch: both sides, four choices, "Use theirs" focused',
    (tester) async {
      final (nav, answer) = await _open(tester, FakeBridge.conflict());

      expect(find.text('Save conflict'), findsOneWidget);
      expect(find.textContaining('Harbor Lights (autosave)'), findsOneWidget);
      expect(find.text('This device'), findsOneWidget);
      expect(find.text('Desktop PC'), findsOneWidget);
      expect(find.textContaining('29 Nov 2026'), findsNWidgets(2));
      expect(find.text('42 min'), findsOneWidget);
      expect(find.text('1 h 05 min'), findsOneWidget);
      for (final label in [
        'Keep mine',
        'Use theirs',
        'Keep both',
        'Play without syncing',
      ]) {
        expect(find.text(label), findsWidgets);
      }

      expect(nav.focusedNode?.id, 'conflict:useTheirs');
      await press(tester, LogicalKeyboardKey.enter);
      expect(await answer, ConflictChoiceDto.useTheirs);
    },
  );

  testWidgets(
    'at session end: "Keep mine" focused and no "Play without syncing"',
    (tester) async {
      final (nav, answer) = await _open(
        tester,
        FakeBridge.conflict(context: 'session_end'),
      );
      expect(find.text('Play without syncing'), findsNothing);
      expect(nav.focusedNode?.id, 'conflict:keepMine');
      await press(tester, LogicalKeyboardKey.enter);
      expect(await answer, ConflictChoiceDto.keepMine);
    },
  );

  for (final (label, choice) in [
    ('Keep mine', ConflictChoiceDto.keepMine),
    ('Use theirs', ConflictChoiceDto.useTheirs),
    ('Keep both', ConflictChoiceDto.keepBoth),
    ('Play without syncing', ConflictChoiceDto.playWithoutSync),
  ]) {
    testWidgets('tapping "$label" answers ${choice.name}', (tester) async {
      final (_, answer) = await _open(tester, FakeBridge.conflict());
      await tapText(tester, label);
      expect(await answer, choice);
      expect(find.text('Save conflict'), findsNothing);
    });
  }

  testWidgets('the choices are reachable with the d-pad', (tester) async {
    final (nav, answer) = await _open(tester, FakeBridge.conflict());
    await press(tester, LogicalKeyboardKey.arrowLeft);
    expect(nav.focusedNode?.id, 'conflict:keepMine');
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, 'conflict:keepBoth');
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'conflict:playWithoutSync');
    await press(tester, LogicalKeyboardKey.enter);
    expect(await answer, ConflictChoiceDto.playWithoutSync);
  });

  testWidgets('Back closes the prompt without answering', (tester) async {
    final (_, answer) = await _open(tester, FakeBridge.conflict());
    await press(tester, LogicalKeyboardKey.escape);
    expect(await answer, isNull);
    expect(find.text('Save conflict'), findsNothing);
  });

  testWidgets(
    'Play on a conflicted game asks, then sends the answer to the core',
    (tester) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      container
          .read(shellProvider.notifier)
          .push(const GameRoute(105, title: 'Harbor Lights'));
      await settle(tester);
      expect(container.read(navControllerProvider).focusedNode?.id, 'play');

      await press(tester, LogicalKeyboardKey.enter);
      expect(bridge.calls, contains('playGame 105'));
      expect(find.byType(ConflictDialog), findsOneWidget);

      await tapText(tester, 'Keep both');
      expect(bridge.lastChoice, ConflictChoiceDto.keepBoth);
      expect(bridge.calls, contains('resolveConflict 1 keepBoth'));
      expect(find.byType(ConflictDialog), findsNothing);
      // Focus is back on the game page.
      expect(
        container.read(navControllerProvider).activeLayer?.scopeId,
        'game/105',
      );
    },
  );

  testWidgets(
    'Play on a game that is not downloaded offers "Download and play"',
    (tester) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      container
          .read(shellProvider.notifier)
          .push(const GameRoute(100, title: 'Lantern Keep'));
      await settle(tester);
      // Simulate the files having gone missing since the page was built.
      bridge.games[0] = FakeBridge.tile(
        100,
        'Lantern Keep',
        install: const InstallStatus.missing(),
      );
      await tapText(tester, 'Play');
      expect(find.text('Download Lantern Keep?'), findsOneWidget);
      // "Download and play" has focus.
      await press(tester, LogicalKeyboardKey.enter);
      expect(bridge.calls, contains('downloadGame 100 true'));
    },
  );
}
