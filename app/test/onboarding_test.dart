import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/keyboard/keyboard_layout.dart';
import 'package:rommdeck/keyboard/on_screen_keyboard.dart';
import 'package:rommdeck/nav/input_mode.dart';
import 'package:rommdeck/nav/nav_widgets.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';
import 'osk_helpers.dart';

/// Onboarding (design 05 §5.5): every step with the controller alone, the
/// Android library and RetroArch checks, and where a run resumes.
void main() {
  setUp(() => InputModes.note(InputMode.pointer));
  tearDown(() => InputModes.note(InputMode.pointer));

  testWidgets('a fresh install goes through every step with the controller '
      'alone, then Home', (tester) async {
    final bridge = FakeBridge(paired: false)
      ..emulators = const [
        EmulatorInfo(
          id: 'retroarch',
          name: 'RetroArch',
          installed: true,
          location: '/usr/bin/retroarch',
          platforms: ['Super Nintendo', 'NES'],
          issues: [],
        ),
      ];
    final container = await pumpApp(tester, bridge);

    // 1 Welcome: "Get started" has focus.
    expect(find.text('Welcome to RommDeck'), findsOneWidget);
    expect(find.text('English'), findsWidgets);
    await pad(tester, bridge, NavAction.confirm);

    // 2 Server: A on the address opens the on-screen keyboard (URL keys
    // and snippets). Up twice reaches the snippets: https://.
    expect(find.text('Your RomM server'), findsOneWidget);
    await pad(tester, bridge, NavAction.confirm);
    expect(find.byType(OnScreenKeyboard), findsOneWidget);
    expect(find.text('.local'), findsOneWidget);
    await pad(tester, bridge, NavAction.up);
    await pad(tester, bridge, NavAction.up);
    await pad(tester, bridge, NavAction.confirm);
    await typeWithPad(
      tester,
      bridge,
      'romm.lan',
      from: const OskPos(0, 0),
      suggestions: kUrlSnippets.length,
      variant: OskVariant.url,
    );
    // Start is Done: the address is checked, then the code appears.
    await pad(tester, bridge, NavAction.start);
    await settle(tester);
    expect(bridge.calls, contains('pairCheckServer https://romm.lan'));

    // 3 Pair: approved on the third poll.
    expect(find.text('RDCK-2026'), findsOneWidget);
    await settle(tester, const Duration(seconds: 7));
    expect(container.read(statusProvider).paired, isTrue);

    // 4 Library folder: the proposal is ready; A uses it.
    expect(find.text('Where should games go?'), findsOneWidget);
    expect(find.text('/storage/emulated/0/RommDeck/Library'), findsOneWidget);
    expect(find.textContaining('96.0 GB free'), findsOneWidget);
    await pad(tester, bridge, NavAction.confirm);
    expect(
      bridge.calls,
      contains('useLibraryRoot /storage/emulated/0/RommDeck/Library'),
    );

    // 5 Emulators: B goes back a step, A continues.
    expect(find.text('Your emulators'), findsOneWidget);
    expect(find.text('RetroArch'), findsOneWidget);
    await pad(tester, bridge, NavAction.back);
    expect(find.text('Where should games go?'), findsOneWidget);
    // B on the library step goes nowhere: pairing is done.
    await pad(tester, bridge, NavAction.back);
    expect(find.text('Where should games go?'), findsOneWidget);
    await pad(tester, bridge, NavAction.confirm);
    await pad(tester, bridge, NavAction.confirm);

    // 7 First sync: progress, then ready; A opens Home.
    expect(find.text('Getting your library'), findsOneWidget);
    await settle(tester, const Duration(seconds: 2));
    expect(find.text('Your library is ready'), findsOneWidget);
    await pad(tester, bridge, NavAction.confirm);
    await settle(tester);
    expect(bridge.calls, contains('onboardingFinish'));
    expect(find.text('RECENTLY PLAYED'), findsOneWidget); // Home's widget
  });

  testWidgets('Android: the library step asks for all-files access first', (
    tester,
  ) async {
    final bridge = FakeBridge()..onboardingDone = false;
    final platform = FakePlatformServices(access: false, folderPicker: false);
    await pumpApp(tester, bridge, platform: platform);
    // A paired install that never finished resumes at the library step.
    expect(find.text('Where should games go?'), findsOneWidget);
    expect(find.textContaining('All files access'), findsOneWidget);
    // Allow access is the focused action; the step checks again after.
    await press(tester, LogicalKeyboardKey.enter);
    expect(platform.requests, 1);
    expect(
      find.textContaining('your emulators can open games from here'),
      findsOneWidget,
    );
    expect(find.text('Type another folder…'), findsOneWidget);
    await tapText(tester, 'Use this folder');
    expect(find.text('Your emulators'), findsOneWidget);
  });

  testWidgets('desktop: another folder from the OS dialog is checked first', (
    tester,
  ) async {
    final bridge = FakeBridge()..onboardingDone = false;
    final platform = FakePlatformServices(
      pickedFolder: '/data/user/0/dev.rommdeck/files',
    );
    await pumpApp(tester, bridge, platform: platform);
    await tapText(tester, 'Choose another folder…');
    expect(platform.picks, 1);
    expect(
      find.textContaining("Emulators can't open games in this folder"),
      findsOneWidget,
    );
    // Not usable: nothing is added.
    await tapText(tester, 'Use this folder');
    expect(bridge.calls.where((c) => c.startsWith('useLibraryRoot')), isEmpty);
    platform.pickedFolder = '/home/me/Games';
    await tapText(tester, 'Choose another folder…');
    await tapText(tester, 'Use this folder');
    expect(bridge.calls, contains('useLibraryRoot /home/me/Games'));
    expect(bridge.defaultRoot, 2);
  });

  testWidgets('Android: RetroArch saves in an unknown folder get the steps to '
      'move them, then the confirmation', (tester) async {
    final bridge = FakeBridge()
      ..onboardingDone = false
      ..retroarchStatus = const RetroArchSaveStatus.unknown()
      ..emulators = const [
        EmulatorInfo(
          id: 'retroarch',
          name: 'RetroArch',
          installed: true,
          location: 'com.retroarch.aarch64',
          platforms: ['Super Nintendo'],
          issues: [],
        ),
      ];
    await pumpApp(
      tester,
      bridge,
      platform: FakePlatformServices(access: true, folderPicker: false),
    );
    await tapText(tester, 'Use this folder');
    expect(find.text('Where does RetroArch keep saves?'), findsOneWidget);
    expect(
      find.textContaining('/storage/emulated/0/RetroArch/saves'),
      findsWidgets,
    );
    await tapText(tester, "I've set it");
    expect(bridge.calls, contains('retroarchConfirmSaves'));
    expect(
      find.text('RetroArch saves to /storage/emulated/0/RetroArch/saves'),
      findsOneWidget,
    );
  });

  testWidgets('the focused Continue stays on screen when the RetroArch steps '
      'appear above it on a short screen', (tester) async {
    final bridge = FakeBridge()
      ..onboardingDone = false
      ..retroarchStatus = const RetroArchSaveStatus.unknown()
      ..emulators = const [
        EmulatorInfo(
          id: 'retroarch',
          name: 'RetroArch',
          installed: true,
          location: 'com.retroarch.aarch64',
          platforms: ['Super Nintendo'],
          issues: [],
        ),
      ];
    const screen = Size(1280, 720);
    final container = await pumpApp(
      tester,
      bridge,
      size: screen,
      platform: FakePlatformServices(access: true, folderPicker: false),
    );
    final nav = container.read(navControllerProvider);
    await tapText(tester, 'Use this folder');
    expect(find.text('Where does RetroArch keep saves?'), findsOneWidget);
    // Continue has focus (the hint says "Continue")...
    expect(nav.focusedNode?.id, 'emulators-done');
    expect(nav.focusInfo.value.confirmLabel, 'Continue');
    // ...and is on screen, above the hints row, not pushed below the fold
    // by the card that arrived after it took focus.
    final button = tester.getRect(
      find
          .byWidgetPredicate(
            (w) => w is NavFocusable && w.id == 'emulators-done',
          )
          .first,
    );
    expect(button.bottom, lessThanOrEqualTo(screen.height - 48));
    expect(button.top, greaterThanOrEqualTo(0));
  });

  testWidgets('signing out starts the wizard again', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    expect(find.text('RECENTLY PLAYED'), findsOneWidget);
    await bridge.signOut();
    await container.read(statusProvider.notifier).refresh();
    await settle(tester);
    expect(find.text('Welcome to RommDeck'), findsOneWidget);
  });
}
