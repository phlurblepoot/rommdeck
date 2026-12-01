import 'dart:io' show Platform;
import 'dart:ui' show AppExitType;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/rd_icon_view.dart';
import 'glyphs.dart';
import 'panels.dart';
import 'shell_state.dart';

/// What the Start menu leads to.
enum MainMenuItem {
  settings('Settings', RdIcons.settings),
  downloads('Downloads', RdIcons.downloads),
  syncCenter('Sync center', RdIcons.sync),
  search('Search', RdIcons.search),
  help('Help and about', RdIcons.help),
  signOut('Sign out', RdIcons.logout),
  quit('Quit RommDeck', RdIcons.close);

  const MainMenuItem(this.label, this.icon);

  final String label;
  final IconData icon;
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
      title: 'RommDeck',
      icon: RdIcons.apps,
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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (status.username != null)
          Padding(
            padding: const EdgeInsets.only(bottom: RdSpace.md),
            child: Text(
              status.demoMode
                  ? 'Signed in as ${status.username} (demo library)'
                  : 'Signed in as ${status.username}',
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
            ),
          ),
        for (final (i, item) in items.indexed)
          PanelRow(
            id: 'menu:${item.name}',
            title: item.label,
            icon: item.icon,
            iconColor: item == MainMenuItem.signOut ? c.danger : null,
            autofocus: i == 0,
            confirmLabel: 'Open',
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
      title: 'Help and about',
      icon: RdIcons.help,
      maxWidth: 620,
      builder: (context, close) => HelpPanel(version: version),
    );

class HelpPanel extends ConsumerWidget {
  const HelpPanel({super.key, required this.version});

  final String version;

  static const _controls = [
    (NavCommand.confirm, 'Open, confirm'),
    (NavCommand.back, 'Back, close'),
    (NavCommand.options, 'Options for the focused item'),
    (NavCommand.search, 'Search'),
    (NavCommand.tabPrev, 'Previous tab'),
    (NavCommand.tabNext, 'Next tab'),
    (NavCommand.panelLeft, 'Activity: downloads and sync'),
    (NavCommand.panelRight, 'Quick settings'),
    (NavCommand.start, 'This menu'),
    (NavCommand.select, 'Menu for the current page'),
    (NavCommand.letterPrev, 'Previous letter in long lists'),
    (NavCommand.letterNext, 'Next letter in long lists'),
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.watch(controllerProvider);
    final c = context.rd;
    final pad = controller.connected
        ? (controller.name ?? 'Your controller')
        : 'No controller connected: showing Xbox names';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PanelSection(
          first: true,
          title: 'Controls',
          trailing: pad,
          children: [
            NavFocusable(
              id: 'help:controls',
              label: 'Controls',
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
                      for (final (command, what) in _controls)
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
          title: 'About',
          children: [
            PanelNote('RommDeck $version', icon: RdIcons.tag),
            const PanelNote(
              'Free software under the GPL-3.0. Your library lives on your RomM server.',
              icon: RdIcons.licence,
            ),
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
