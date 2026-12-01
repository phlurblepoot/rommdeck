import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/nav/input_mode.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

const _tall = Size(1280, 2600);

/// Onboarding's steps reopened from Settings (design 05 §5.5), and device
/// rename (02 §2.3).
void main() {
  setUp(() => InputModes.note(InputMode.pointer));

  Future<FakeBridge> openSettings(
    WidgetTester tester, {
    FakeBridge? fake,
  }) async {
    final bridge = fake ?? FakeBridge();
    final container = await pumpApp(tester, bridge, size: _tall);
    container.read(shellProvider.notifier).selectTab(ShellTab.settings);
    await settle(tester);
    return bridge;
  }

  testWidgets('renames this device here and in RomM', (tester) async {
    final bridge = await openSettings(tester);
    expect(find.text('Test device'), findsWidgets);
    await tapText(tester, 'Rename this device');
    expect(
      find.text(
        'RomM shows this name in its list of devices, and on '
        'saves made here.',
      ),
      findsOneWidget,
    );
    await tester.enterText(find.byType(TextField).last, 'Living room PC');
    await tapText(tester, 'Rename');
    expect(bridge.calls, contains('renameDevice Living room PC'));
    expect(find.text('Living room PC'), findsWidgets);
    expect(
      find.text('Renamed to Living room PC here and in RomM'),
      findsOneWidget,
    );
  });

  testWidgets('a rename RomM did not take says so', (tester) async {
    final bridge = await openSettings(
      tester,
      fake: FakeBridge()..renameReachesServer = false,
    );
    await tapText(tester, 'Rename this device');
    await tester.enterText(find.byType(TextField).last, 'Kitchen');
    await tapText(tester, 'Rename');
    expect(bridge.calls, contains('renameDevice Kitchen'));
    expect(find.textContaining('Saved on this device'), findsOneWidget);
  });

  testWidgets('library folders: the picker sets where new downloads go', (
    tester,
  ) async {
    final bridge = await openSettings(
      tester,
      fake: FakeBridge()..proposedRoot = '/storage/emulated/0/RommDeck/Library',
    );
    expect(
      find.text('New downloads go to /storage/emulated/0/RommDeck/Library'),
      findsOneWidget,
    );
    await tapText(tester, 'Choose where new downloads go…');
    expect(find.text('Where should games go?'), findsOneWidget);
    // "Use for new downloads" has focus; Confirm uses the folder.
    await press(tester, LogicalKeyboardKey.enter);
    expect(
      bridge.calls,
      contains('useLibraryRoot /storage/emulated/0/RommDeck/Library'),
    );
    expect(find.text('Where should games go?'), findsNothing);
  });

  testWidgets('emulator setup reopens the emulators step', (tester) async {
    final bridge = await openSettings(
      tester,
      fake: FakeBridge()
        ..emulators = const [
          EmulatorInfo(
            id: 'retroarch',
            name: 'RetroArch',
            installed: true,
            platforms: ['NES'],
            issues: [],
          ),
        ],
    );
    await tapText(tester, 'Emulator setup…');
    expect(find.text('Your emulators'), findsOneWidget);
    // The dialog's Rescan (Settings has one too, behind it).
    await tester.tap(find.text('Rescan').last);
    await settle(tester);
    expect(bridge.calls, contains('rescanEmulators'));
    await tester.tap(find.text('Done').last);
    await settle(tester);
    expect(find.text('Your emulators'), findsNothing);
  });

  testWidgets('change server: the address, then pairing; closing cancels', (
    tester,
  ) async {
    final bridge = await openSettings(tester);
    await tapText(tester, 'Change server…');
    expect(find.text('Your RomM server'), findsOneWidget);
    await tester.enterText(find.byType(TextField).last, 'other.example');
    await tapText(tester, 'Continue');
    expect(bridge.calls, contains('pairStart https://other.example'));
    expect(find.text('RDCK-2026'), findsOneWidget);
    await tapText(tester, 'Cancel');
    expect(bridge.calls, contains('pairCancel'));
    expect(find.text('Your RomM server'), findsOneWidget);
  });
}
