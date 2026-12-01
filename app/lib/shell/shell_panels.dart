import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../pages/settings_page.dart' show kAppVersion;
import '../widgets/dialogs.dart';
import '../widgets/rd_icon_view.dart';
import 'activity_panel.dart';
import 'main_menu.dart';
import 'notification_center.dart';
import 'panels.dart';
import 'quick_settings.dart';

export 'panels.dart' show ShellPanel, panelForCommand;

/// Whether a panel is showing, per app (its navigation root).
final _showing = Expando<bool>('shell panel');

/// Opens [panel] from the shell, then follows where it leads: LT, RT or
/// Start pressed inside a panel switches to theirs (the same one again just
/// closes it), and the Start menu's choices act once it has closed. One
/// panel at a time; focus returns to the page when the last one closes.
Future<void> openShellPanel(BuildContext context, ShellPanel panel) async {
  final root = NavRoot.of(context);
  if (_showing[root] ?? false) return;
  _showing[root] = true;
  try {
    ShellPanel? next = panel;
    while (next != null) {
      if (!context.mounted) return;
      final current = next;
      final result = await _show(context, current);
      if (!context.mounted) return;
      next = switch (result) {
        final ShellPanel p when p != current => p,
        final MainMenuItem item => await _menuChoice(context, item),
        _ => null,
      };
    }
  } finally {
    _showing[root] = false;
  }
}

Future<Object?> _show(BuildContext context, ShellPanel panel) =>
    switch (panel) {
      ShellPanel.activity => showActivityPanel(context),
      ShellPanel.quickSettings => showQuickSettings(context),
      ShellPanel.mainMenu => showMainMenu(context),
      ShellPanel.syncCenter => showSyncCenter(context),
      ShellPanel.notifications => showNotificationCenter(context),
      ShellPanel.help => showHelp(context, version: kAppVersion),
    };

/// Acts on a Start menu choice; returns the panel it leads to, if any.
Future<ShellPanel?> _menuChoice(BuildContext context, MainMenuItem item) async {
  final container = ProviderScope.containerOf(context, listen: false);
  final shell = container.read(shellProvider.notifier);
  switch (item) {
    case MainMenuItem.settings:
      shell.selectTab(ShellTab.settings);
    case MainMenuItem.downloads:
      shell.selectTab(ShellTab.downloads);
    case MainMenuItem.syncCenter:
      return ShellPanel.syncCenter;
    case MainMenuItem.search:
      shell.openSearch();
    case MainMenuItem.help:
      return ShellPanel.help;
    case MainMenuItem.signOut:
      await signOutFlow(context);
    case MainMenuItem.quit:
      await quitApp();
  }
  return null;
}

/// Asks, then signs out of RomM: downloads and saves stay on the device.
Future<void> signOutFlow(BuildContext context) async {
  final container = ProviderScope.containerOf(context, listen: false);
  final l = context.l10n;
  final ok = await confirmDialog(
    context,
    scopeId: 'dialog/sign-out',
    title: l.signOutTitle,
    message: l.signOutMessage,
    confirmLabel: l.signOutConfirm,
    icon: RdIcons.logout,
    danger: true,
  );
  if (!ok) return;
  try {
    await container.read(bridgeProvider).signOut();
    container.read(shellProvider.notifier).reset();
    await container.read(statusProvider.notifier).refresh();
  } catch (e) {
    container
        .read(toastProvider.notifier)
        .showText(
          NoticeLevel.error,
          (l) => l.errorCouldNotSignOut(describeError(e)),
        );
  }
}
