import 'dart:io' show Platform;
import 'dart:ui' show AppExitType;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/rd_icon_view.dart';
import 'glyphs.dart';
import 'panels.dart';
import 'shell_state.dart';

/// What the Start menu leads to.
enum MainMenuItem {
  settings(RdIcons.settings),
  downloads(RdIcons.downloads),
  syncCenter(RdIcons.sync),
  search(RdIcons.search),
  help(RdIcons.help),
  signOut(RdIcons.logout),
  quit(RdIcons.quit);

  const MainMenuItem(this.icon);

  final IconData icon;

  String label(AppLocalizations l) => switch (this) {
    MainMenuItem.settings => l.menuSettings,
    MainMenuItem.downloads => l.menuDownloads,
    MainMenuItem.syncCenter => l.menuSyncCenter,
    MainMenuItem.search => l.menuSearch,
    MainMenuItem.help => l.menuHelp,
    MainMenuItem.signOut => l.menuSignOut,
    MainMenuItem.quit => l.menuQuit,
  };
}

/// Quit is for desktops; mobile OSes close apps themselves.
bool get canQuit =>
    !kIsWeb && (Platform.isWindows || Platform.isLinux || Platform.isMacOS);

/// Start: the main menu (design 05 §5.1). Resolves to the chosen item; the
/// shell acts on it once the menu has closed.
Future<Object?> showMainMenu(BuildContext context, {bool? quit}) =>
    showShellPanel(
      context,
      scopeId: 'panel/main-menu',
      side: PanelSide.center,
      title: context.l10n.appTitle,
      icon: RdIcons.menu,
      maxWidth: 420,
      builder: (context, close) =>
          MainMenu(onChoose: close, showQuit: quit ?? canQuit),
    );

class MainMenu extends ConsumerWidget {
  const MainMenu({super.key, required this.onChoose, required this.showQuit});

  final void Function([Object? result]) onChoose;
  final bool showQuit;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(statusProvider);
    final items = [
      MainMenuItem.settings,
      MainMenuItem.downloads,
      MainMenuItem.syncCenter,
      MainMenuItem.search,
      MainMenuItem.help,
      if (status.paired) MainMenuItem.signOut,
      if (showQuit) MainMenuItem.quit,
    ];
    final c = context.rd;
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (status.username != null)
          Padding(
            padding: const EdgeInsets.only(bottom: RdSpace.md),
            child: Text(
              status.demoMode
                  ? l.menuSignedInDemo(status.username!)
                  : l.menuSignedIn(status.username!),
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
            ),
          ),
        for (final (i, item) in items.indexed)
          PanelRow(
            id: 'menu:${item.name}',
            title: item.label(l),
            icon: item.icon,
            iconColor: item == MainMenuItem.signOut ? c.danger : null,
            autofocus: i == 0,
            confirmLabel: l.hintOpen,
            onPressed: () => onChoose(item),
          ),
      ],
    );
  }
}

/// Help and about: the controls on the controller in use, and the version.
Future<Object?> showHelp(BuildContext context, {required String version}) =>
    showShellPanel(
      context,
      scopeId: 'panel/help',
      side: PanelSide.center,
      title: context.l10n.menuHelp,
      icon: RdIcons.help,
      maxWidth: 620,
      builder: (context, close) => HelpPanel(version: version),
    );

class HelpPanel extends ConsumerWidget {
  const HelpPanel({super.key, required this.version});

  final String version;

  static List<(NavCommand, String)> _controls(AppLocalizations l) => [
    (NavCommand.confirm, l.helpConfirm),
    (NavCommand.back, l.helpBack),
    (NavCommand.options, l.helpOptions),
    (NavCommand.search, l.helpSearch),
    (NavCommand.tabPrev, l.helpTabPrev),
    (NavCommand.tabNext, l.helpTabNext),
    (NavCommand.panelLeft, l.helpPanelLeft),
    (NavCommand.panelRight, l.helpPanelRight),
    (NavCommand.start, l.helpStart),
    (NavCommand.select, l.helpSelect),
    (NavCommand.letterPrev, l.helpLetterPrev),
    (NavCommand.letterNext, l.helpLetterNext),
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.watch(controllerProvider);
    final c = context.rd;
    final l = context.l10n;
    final pad = controller.connected
        ? (controller.name ?? l.helpYourController)
        : l.helpNoController;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PanelSection(
          first: true,
          title: l.helpControls,
          trailing: pad,
          children: [
            NavFocusable(
              id: 'help:controls',
              label: l.helpControls,
              // The list itself is what a screen reader should read.
              excludeChildSemantics: false,
              autofocus: true,
              focusScale: 1.01,
              radius: context.radii.lg,
              child: panelInk(
                Container(
                  padding: const EdgeInsets.all(RdSpace.md),
                  decoration: BoxDecoration(
                    color: c.chip.withValues(alpha: c.chip.a * 0.7),
                    borderRadius: BorderRadius.circular(context.radii.lg),
                  ),
                  child: Column(
                    children: [
                      for (final (command, what) in _controls(l))
                        Padding(
                          padding: const EdgeInsets.symmetric(
                            vertical: RdSpace.xs,
                          ),
                          child: Row(
                            children: [
                              SizedBox(
                                width: 84,
                                child: Align(
                                  alignment: Alignment.centerLeft,
                                  child: CommandGlyph(command),
                                ),
                              ),
                              Expanded(
                                child: Text(
                                  what,
                                  style: context.text.bodyLarge,
                                ),
                              ),
                            ],
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
        PanelSection(
          title: l.helpAbout,
          children: [
            PanelNote(l.helpVersion(version), icon: RdIcons.tag),
            PanelNote(l.helpLicence, icon: RdIcons.licence),
          ],
        ),
      ],
    );
  }
}

/// Quits on desktop: the OS closes the window and the core with it.
Future<void> quitApp() async {
  await ServicesBinding.instance.exitApplication(AppExitType.required);
}
