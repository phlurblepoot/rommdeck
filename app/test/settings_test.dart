import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/shell/bottom_bar.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// A window tall enough for the whole Settings list, so its last button is
/// built and on screen.
const _tall = Size(1280, 2400);

/// Opens Settings.
Future<void> _toSettings(WidgetTester tester) async {
  await tester.tap(
    find.descendant(
      of: find.byType(ShellTabBar),
      matching: find.text('Settings'),
    ),
  );
  await settle(tester);
  expect(find.text('Export diagnostics'), findsOneWidget);
}

void main() {
  testWidgets('desktop: Export diagnostics saves into the picked folder', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final platform = FakePlatformServices(
      pickedFolder: '/home/someone/Downloads',
    );
    await pumpApp(tester, bridge, platform: platform, size: _tall);
    await _toSettings(tester);
    expect(
      find.textContaining('no tokens and no server address'),
      findsOneWidget,
    );

    await tapText(tester, 'Export diagnostics');
    expect(platform.picks, 1);
    expect(bridge.calls, contains('exportDiagnostics /home/someone/Downloads'));
    expect(find.text('Diagnostics saved'), findsOneWidget);
    expect(
      find.textContaining(
        '/home/someone/Downloads/RommDeck-diagnostics-20261130T101500Z.zip',
      ),
      findsOneWidget,
    );
    await tapText(tester, 'OK');
    expect(find.text('Diagnostics saved'), findsNothing);
  });

  testWidgets('desktop: cancelling the folder dialog exports nothing', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final platform = FakePlatformServices();
    await pumpApp(tester, bridge, platform: platform, size: _tall);
    await _toSettings(tester);
    await tapText(tester, 'Export diagnostics');
    expect(platform.picks, 1);
    expect(
      bridge.calls.where((c) => c.startsWith('exportDiagnostics')),
      isEmpty,
    );
    expect(find.text('Diagnostics saved'), findsNothing);
  });

  testWidgets('Android: no picker; Download with all-files access, else the '
      "app's folder", (tester) async {
    const appFiles = '/storage/emulated/0/Android/data/dev.rommdeck.app/files';
    // (all-files access, folder written to)
    const table = [(true, '/storage/emulated/0/Download'), (false, appFiles)];
    for (final (access, folder) in table) {
      final bridge = FakeBridge();
      final platform = FakePlatformServices(
        access: access,
        folderPicker: false,
        appFiles: appFiles,
      );
      await pumpApp(tester, bridge, platform: platform, size: _tall);
      await _toSettings(tester);
      await tapText(tester, 'Export diagnostics');
      expect(platform.picks, 0);
      expect(
        bridge.calls,
        contains('exportDiagnostics $folder'),
        reason: '$access',
      );
      expect(
        find.textContaining('$folder/RommDeck-diagnostics-'),
        findsOneWidget,
      );
      await tapText(tester, 'OK');
    }
  });

  testWidgets('a failed export says why', (tester) async {
    final bridge = FakeBridge()..exportError = 'disk full';
    await pumpApp(
      tester,
      bridge,
      platform: FakePlatformServices(pickedFolder: '/tmp/out'),
      size: _tall,
    );
    await _toSettings(tester);
    await tapText(tester, 'Export diagnostics');
    expect(find.text('Diagnostics saved'), findsNothing);
    expect(
      find.textContaining('Could not export diagnostics: disk full'),
      findsOneWidget,
    );
  });

  testWidgets('Export diagnostics is reachable with the controller', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(
      tester,
      bridge,
      platform: FakePlatformServices(pickedFolder: '/tmp/out'),
    );
    final nav = container.read(navControllerProvider);
    // LB: Home → Settings.
    await press(tester, LogicalKeyboardKey.keyQ);
    for (
      var i = 0;
      i < 20 && nav.focusedNode?.id != 'export-diagnostics';
      i++
    ) {
      await press(tester, LogicalKeyboardKey.arrowDown);
    }
    expect(nav.focusedNode?.id, 'export-diagnostics');
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.calls, contains('exportDiagnostics /tmp/out'));
    expect(find.text('Diagnostics saved'), findsOneWidget);
    // The dialog's OK has focus; Confirm closes it and focus returns.
    await press(tester, LogicalKeyboardKey.enter);
    expect(find.text('Diagnostics saved'), findsNothing);
    expect(nav.focusedNode?.id, 'export-diagnostics');
  });
}
