import 'dart:io' show Platform;

import 'package:file_selector_platform_interface/file_selector_platform_interface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/config.dart';
import '../core/providers.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/section.dart';
import 'downloads_page.dart';

const kAppVersion = '0.1.0 (Milestone 1)';

/// Settings (design 05 §5.5): server and account, library folders, emulators,
/// appearance and about.
class SettingsPage extends ConsumerWidget {
  const SettingsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(settingsProvider);
    final status = ref.watch(statusProvider);
    return NavScope(
      scopeId: const SettingsRoute().scopeId,
      child: settings.when(
        skipLoadingOnRefresh: true,
        loading: () => const PageLoading(),
        error: (e, _) => PageError(
          error: e,
          onRetry: () => ref.invalidate(settingsProvider),
        ),
        data: (s) => ListView(
          key: const PageStorageKey('settings/scroll'),
          padding: const EdgeInsets.all(RdSpace.xl),
          children: [
            Text('Settings', style: context.text.headlineMedium),
            const SizedBox(height: RdSpace.lg),
            const SectionHeader('Server and account'),
            _Card(
              navId: 'server',
              label: 'Server',
              child: Column(
                children: [
                  _Fact(
                    'Server',
                    s.serverUrl ?? status.serverUrl ?? 'Not connected',
                    icon: Icons.dns_rounded,
                  ),
                  _Fact(
                    'RomM version',
                    status.serverVersion ?? 'Unknown',
                    icon: Icons.info_outline_rounded,
                  ),
                  _Fact(
                    'Signed in as',
                    s.username ?? status.username ?? '—',
                    icon: Icons.person_rounded,
                  ),
                  _Fact(
                    'This device',
                    s.deviceName ?? '—',
                    icon: Icons.devices_rounded,
                  ),
                  _Fact(
                    'Connection',
                    status.online ? 'Online' : 'Offline',
                    icon: Icons.wifi_rounded,
                  ),
                ],
              ),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'sign-out',
                label: 'Sign out',
                icon: Icons.logout_rounded,
                kind: RdButtonKind.danger,
                onPressed: () => _signOut(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('Library folders'),
            for (final root in s.libraryRoots)
              RootCard(root: root, navId: 'settings-root:${root.id}'),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'add-root',
                label: 'Add a folder',
                icon: Icons.create_new_folder_rounded,
                onPressed: () => _addRoot(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(
              'Emulators',
              trailing: '${s.emulators.where((e) => e.installed).length} found',
            ),
            for (final emu in s.emulators) _EmulatorCard(emu: emu),
            Align(
              alignment: Alignment.centerLeft,
              child: Wrap(
                spacing: RdSpace.md,
                runSpacing: RdSpace.sm,
                children: [
                  RdButton(
                    id: 'rescan',
                    label: 'Rescan',
                    icon: Icons.refresh_rounded,
                    onPressed: () async {
                      await ref.read(bridgeProvider).rescanEmulators();
                      ref.invalidate(settingsProvider);
                      ref
                          .read(toastProvider.notifier)
                          .show(NoticeLevel.success, 'Emulators rescanned');
                    },
                  ),
                  // Desktop: point at an emulator RommDeck did not find.
                  if (_isDesktop)
                    for (final emu in s.emulators)
                      RdButton(
                        id: 'locate:${emu.id}',
                        label: 'Locate ${emu.name}…',
                        icon: Icons.folder_open_rounded,
                        onPressed: () => _locateEmulator(ref, emu),
                      ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('Appearance'),
            _Card(
              navId: 'appearance',
              label: 'Appearance',
              focusable: false,
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      'Light or dark',
                      style: context.text.titleMedium,
                    ),
                  ),
                  RdSegmented<ThemeMode>(
                    idPrefix: 'theme',
                    options: const [
                      (ThemeMode.light, 'Light', Icons.light_mode_rounded),
                      (ThemeMode.dark, 'Dark', Icons.dark_mode_rounded),
                      (
                        ThemeMode.system,
                        'System',
                        Icons.brightness_auto_rounded,
                      ),
                    ],
                    selected: ref.watch(themeModeProvider),
                    onChanged: ref.read(themeModeProvider.notifier).set,
                  ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('About'),
            _Card(
              navId: 'about',
              label: 'About RommDeck',
              child: Column(
                children: [
                  const _Fact('Version', kAppVersion, icon: Icons.tag_rounded),
                  _Fact(
                    'Mode',
                    status.demoMode || kDemoMode
                        ? 'Demo library'
                        : 'Connected to RomM',
                    icon: Icons.science_rounded,
                  ),
                  const _Fact('Licence', 'GPL-3.0', icon: Icons.gavel_rounded),
                  const _Fact(
                    'Built with',
                    'Rust and Flutter',
                    icon: Icons.build_rounded,
                  ),
                ],
              ),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'export-diagnostics',
                label: 'Export diagnostics',
                icon: Icons.bug_report_rounded,
                onPressed: () => _exportDiagnostics(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.sm),
            Text(
              'Saves a zip of RommDeck\'s logs and setup for a bug report. '
              'It holds no tokens and no server address.',
              style: context.text.bodySmall?.copyWith(
                color: context.rd.textMuted,
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// Settings → About → Export diagnostics (design 01 §1.8). Desktop asks
  /// for a folder; Android, which has no picker, saves to Download (with
  /// all-files access) or the app's own shared folder, as the core decides.
  Future<void> _exportDiagnostics(BuildContext context, WidgetRef ref) async {
    final container = ProviderScope.containerOf(context, listen: false);
    final bridge = container.read(bridgeProvider);
    final platform = container.read(platformServicesProvider);
    final toast = container.read(toastProvider.notifier);
    try {
      final String? folder;
      if (platform.hasFolderPicker) {
        folder = await platform.pickFolder(confirmButtonText: 'Save here');
        if (folder == null) return; // Cancelled.
      } else {
        folder = await bridge.androidExportFolder(
          allFilesAccess: await platform.hasAllFilesAccess() ?? false,
          appFilesDir: await platform.appFilesFolder(),
        );
      }
      if (folder == null) {
        toast.show(
          NoticeLevel.error,
          'Could not export diagnostics: shared storage is not available',
        );
        return;
      }
      final path = await bridge.exportDiagnostics(folder);
      if (!context.mounted) {
        toast.show(NoticeLevel.success, 'Diagnostics saved to $path');
        return;
      }
      await infoDialog(
        context,
        scopeId: 'dialog/diagnostics',
        title: 'Diagnostics saved',
        icon: Icons.bug_report_rounded,
        message:
            'Attach this file to your bug report. It holds RommDeck\'s logs '
            'and setup, without tokens or your server\'s address.\n\n$path',
      );
    } catch (e) {
      toast.show(NoticeLevel.error, 'Could not export diagnostics: $e');
    }
  }

  Future<void> _signOut(BuildContext context, WidgetRef ref) async {
    final container = ProviderScope.containerOf(context, listen: false);
    final ok = await confirmDialog(
      context,
      scopeId: 'dialog/sign-out',
      title: 'Sign out of RomM?',
      message: 'Downloaded games and saves stay on this device. You can pair again at any time.',
      confirmLabel: 'Sign out',
      icon: Icons.logout_rounded,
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
          .show(NoticeLevel.error, 'Could not sign out: $e');
    }
  }

  Future<void> _addRoot(BuildContext context, WidgetRef ref) async {
    final container = ProviderScope.containerOf(context, listen: false);
    final controller = TextEditingController();
    final path = await showRdDialog<String>(
      context,
      scopeId: 'dialog/add-root',
      builder: (context, close) => RdDialogBody(
        title: 'Add a library folder',
        icon: Icons.create_new_folder_rounded,
        message: 'Games can be downloaded to any folder you add. Type its full path.',
        content: NavTextField(
          id: 'path',
          controller: controller,
          hint: '/path/to/games',
          icon: Icons.folder_rounded,
          autofocus: true,
          onSubmitted: (v) => close(v),
        ),
        actions: [
          RdButton(id: 'cancel', label: 'Cancel', onPressed: close),
          RdButton(
            id: 'add',
            label: 'Add',
            kind: RdButtonKind.primary,
            onPressed: () => close(controller.text),
          ),
        ],
      ),
    );
    controller.dispose();
    if (path == null || path.trim().isEmpty) return;
    try {
      await container.read(bridgeProvider).addLibraryRoot(path.trim());
      container.invalidate(settingsProvider);
      container
          .read(toastProvider.notifier)
          .show(NoticeLevel.success, 'Added $path');
    } catch (e) {
      container
          .read(toastProvider.notifier)
          .show(NoticeLevel.error, 'Could not add the folder: $e');
    }
  }
}

class _Card extends StatelessWidget {
  const _Card({
    required this.navId,
    required this.label,
    required this.child,
    this.focusable = true,
  });

  final String navId;
  final String label;
  final Widget child;
  final bool focusable;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final body = Container(
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(RdRadius.lg),
      ),
      child: child,
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: focusable
          ? NavFocusable(
              id: navId,
              label: label,
              focusScale: 1.015,
              radius: RdRadius.lg,
              child: body,
            )
          : body,
    );
  }
}

class _Fact extends StatelessWidget {
  const _Fact(this.label, this.value, {this.icon});

  final String label;
  final String value;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        children: [
          if (icon != null) ...[
            Icon(icon, size: 18, color: c.textFaint),
            const SizedBox(width: RdSpace.md),
          ],
          SizedBox(
            width: 150,
            child: Text(
              label,
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
            ),
          ),
          Expanded(
            child: Text(
              value,
              style: context.text.bodyMedium?.copyWith(
                fontWeight: FontWeight.w600,
              ),
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
  }
}

class _EmulatorCard extends StatelessWidget {
  const _EmulatorCard({required this.emu});

  final EmulatorInfo emu;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return _Card(
      navId: 'emulator:${emu.id}',
      label: emu.name,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(
                Icons.sports_esports_rounded,
                color: emu.installed ? RdAccent.primary : c.textFaint,
              ),
              const SizedBox(width: RdSpace.sm),
              Text(emu.name, style: context.text.titleMedium),
              const SizedBox(width: RdSpace.sm),
              InfoChip(
                emu.installed ? 'Installed' : 'Not installed',
                icon: emu.installed
                    ? Icons.check_circle_rounded
                    : Icons.remove_circle_outline_rounded,
                color: emu.installed ? c.success : null,
              ),
              if (emu.location != null) ...[
                const SizedBox(width: RdSpace.md),
                Expanded(
                  child: Text(
                    emu.location!,
                    style: context.text.bodySmall,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ],
          ),
          if (emu.platforms.isNotEmpty) ...[
            const SizedBox(height: RdSpace.sm),
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [for (final p in emu.platforms) InfoChip(p)],
            ),
          ],
          for (final issue in emu.issues)
            Padding(
              padding: const EdgeInsets.only(top: RdSpace.sm),
              child: Row(
                children: [
                  Icon(Icons.warning_amber_rounded, color: c.warning, size: 18),
                  const SizedBox(width: RdSpace.sm),
                  Expanded(
                    child: Text(
                      issue,
                      style: context.text.bodyMedium?.copyWith(
                        color: c.warning,
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

bool get _isDesktop =>
    Platform.isWindows || Platform.isLinux || Platform.isMacOS;

/// Let the user pick an emulator's executable with the OS file dialog.
Future<void> _locateEmulator(WidgetRef ref, EmulatorInfo emu) async {
  final file = await FileSelectorPlatform.instance.openFile(
    confirmButtonText: 'Use this program',
    acceptedTypeGroups: [
      if (Platform.isWindows)
        const XTypeGroup(label: 'Programs', extensions: ['exe'])
      else
        const XTypeGroup(label: 'Programs'),
    ],
  );
  if (file == null) return;
  final toast = ref.read(toastProvider.notifier);
  try {
    await ref.read(bridgeProvider).setEmulatorLocation(emu.id, file.path);
    ref.invalidate(settingsProvider);
    toast.show(NoticeLevel.success, '${emu.name} set to ${file.path}');
  } catch (e) {
    toast.show(NoticeLevel.error, 'Could not use that file: $e');
  }
}
