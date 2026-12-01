import 'dart:io' show Platform;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/config.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../onboarding/emulators_step.dart';
import '../onboarding/setup_dialogs.dart';
import '../theme/frame_times.dart';
import '../sound/sound_settings.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/appearance_controls.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/section.dart';
import 'downloads_page.dart';
import '../widgets/rd_icon_view.dart';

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
                    icon: RdIcons.server,
                  ),
                  _Fact(
                    'RomM version',
                    status.serverVersion ?? 'Unknown',
                    icon: RdIcons.info,
                  ),
                  _Fact(
                    'Signed in as',
                    s.username ?? status.username ?? '—',
                    icon: RdIcons.user,
                  ),
                  _Fact(
                    'This device',
                    s.deviceName ?? '—',
                    icon: RdIcons.devices,
                  ),
                  _Fact(
                    'Connection',
                    status.online ? 'Online' : 'Offline',
                    icon: RdIcons.wifi,
                  ),
                ],
              ),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: Wrap(
                spacing: RdSpace.md,
                runSpacing: RdSpace.sm,
                children: [
                  RdButton(
                    id: 'rename-device',
                    label: 'Rename this device',
                    icon: RdIcons.devices,
                    onPressed: () => showRenameDevice(
                      context,
                      ref,
                      current: s.deviceName ?? '',
                    ),
                  ),
                  RdButton(
                    id: 'change-server',
                    label: 'Change server…',
                    icon: RdIcons.server,
                    onPressed: () => showServerSetup(context),
                  ),
                ],
              ),
            ),
            // On its own line, so moving down from the card never lands on
            // it first.
            const SizedBox(height: RdSpace.sm),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'sign-out',
                label: 'Sign out',
                icon: RdIcons.logout,
                kind: RdButtonKind.danger,
                onPressed: () => _signOut(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('Library folders'),
            for (final root in s.libraryRoots)
              RootCard(root: root, navId: 'settings-root:${root.id}'),
            _NewDownloadsLine(roots: s.libraryRoots),
            Align(
              alignment: Alignment.centerLeft,
              child: Wrap(
                spacing: RdSpace.md,
                runSpacing: RdSpace.sm,
                children: [
                  RdButton(
                    id: 'library-setup',
                    label: 'Choose where new downloads go…',
                    icon: RdIcons.folderOpen,
                    onPressed: () async {
                      await showLibrarySetup(context);
                      ref.invalidate(defaultLibraryRootProvider);
                    },
                  ),
                  RdButton(
                    id: 'add-root',
                    label: 'Add a folder',
                    icon: RdIcons.folderAdd,
                    onPressed: () => _addRoot(context, ref),
                  ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(
              'Emulators',
              trailing: '${s.emulators.where((e) => e.installed).length} found',
            ),
            for (final emu in s.emulators) _EmulatorCard(emu: emu),
            const _RetroArchLine(),
            Align(
              alignment: Alignment.centerLeft,
              child: Wrap(
                spacing: RdSpace.md,
                runSpacing: RdSpace.sm,
                children: [
                  RdButton(
                    id: 'emulator-setup',
                    label: 'Emulator setup…',
                    icon: RdIcons.gamepad,
                    onPressed: () => showEmulatorSetup(context),
                  ),
                  RdButton(
                    id: 'rescan',
                    label: 'Rescan',
                    icon: RdIcons.refresh,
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
                        icon: RdIcons.folderOpen,
                        onPressed: () => locateEmulator(ref, emu),
                      ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('Appearance'),
            const _Card(
              navId: 'appearance',
              label: 'Appearance',
              focusable: false,
              child: AppearanceSettings(),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('Sound and music'),
            const _Card(
              navId: 'sound',
              label: 'Sound and music',
              focusable: false,
              child: SoundSettings(),
            ),
            const SizedBox(height: RdSpace.xl),
            const SectionHeader('About'),
            _Card(
              navId: 'about',
              label: 'About RommDeck',
              child: Column(
                children: [
                  // A long press on the version shows frame times too.
                  GestureDetector(
                    onLongPress: () =>
                        ref.read(frameTimesOnProvider.notifier).toggle(),
                    child: const _Fact(
                      'Version',
                      kAppVersion,
                      icon: RdIcons.tag,
                    ),
                  ),
                  _Fact(
                    'Mode',
                    status.demoMode || kDemoMode
                        ? 'Demo library'
                        : 'Connected to RomM',
                    icon: RdIcons.science,
                  ),
                  const _Fact('Licence', 'GPL-3.0', icon: RdIcons.licence),
                  const _Fact(
                    'Built with',
                    'Rust and Flutter',
                    icon: RdIcons.tool,
                  ),
                ],
              ),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'export-diagnostics',
                label: 'Export diagnostics',
                icon: RdIcons.bug,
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
            const SizedBox(height: RdSpace.lg),
            Align(
              alignment: Alignment.centerLeft,
              child: RdToggleChip(
                id: 'frame-times',
                label: 'Show frame times',
                icon: RdIcons.chart,
                selected: ref.watch(frameTimesOnProvider),
                onChanged: ref.read(frameTimesOnProvider.notifier).set,
              ),
            ),
            const SizedBox(height: RdSpace.sm),
            Text(
              'For measuring smoothness: each page\'s frame times on screen, '
              'and a line per page in the log. Until RommDeck restarts.',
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
        icon: RdIcons.bug,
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
          .show(NoticeLevel.error, 'Could not sign out: $e');
    }
  }

  Future<void> _addRoot(BuildContext context, WidgetRef ref) async {
    final container = ProviderScope.containerOf(context, listen: false);
    final path = await showTextPrompt(
      context,
      scopeId: 'dialog/add-root',
      title: 'Add a library folder',
      icon: RdIcons.folderAdd,
      fieldIcon: RdIcons.folder,
      message:
          'Games can be downloaded to any folder you add. Type its full path.',
      label: 'Folder',
      hint: '/path/to/games',
      confirmLabel: 'Add',
      keyboardType: TextInputType.url,
    );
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
        borderRadius: BorderRadius.circular(context.radii.lg),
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
              radius: context.radii.lg,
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
            RdIconView(icon, size: 18, color: c.textFaint),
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
              RdIconView(
                RdIcons.gamepad,
                color: emu.installed ? context.rd.accentColor : c.textFaint,
              ),
              const SizedBox(width: RdSpace.sm),
              Text(emu.name, style: context.text.titleMedium),
              const SizedBox(width: RdSpace.sm),
              InfoChip(
                emu.installed ? 'Installed' : 'Not installed',
                icon: emu.installed ? RdIcons.checkCircle : RdIcons.remove,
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
                  RdIconView(RdIcons.warning, color: c.warning, size: 18),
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

/// Which library folder new downloads go to.
final defaultLibraryRootProvider = FutureProvider.autoDispose<int?>((ref) {
  ref.watch(settingsProvider);
  return ref.watch(bridgeProvider).defaultLibraryRoot();
});

/// "New downloads go to …", and a way to pick another of the folders.
class _NewDownloadsLine extends ConsumerWidget {
  const _NewDownloadsLine({required this.roots});

  final List<LibraryRootInfo> roots;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final id = ref.watch(defaultLibraryRootProvider).value;
    final current = roots.where((r) => r.id == id).firstOrNull;
    final others = roots.where((r) => r.id != id).toList();
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (current != null)
            Row(
              children: [
                RdIconView(
                  RdIcons.download,
                  size: 18,
                  color: context.rd.textMuted,
                ),
                const SizedBox(width: RdSpace.sm),
                Expanded(
                  child: Text(
                    'New downloads go to ${current.path}',
                    key: const ValueKey('new-downloads-root'),
                    style: context.text.bodyMedium?.copyWith(
                      color: context.rd.textMuted,
                    ),
                  ),
                ),
              ],
            ),
          if (others.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: RdSpace.sm),
              child: Wrap(
                spacing: RdSpace.sm,
                runSpacing: RdSpace.sm,
                children: [
                  for (final r in others)
                    RdButton(
                      id: 'default-root:${r.id}',
                      label: 'Use ${r.path} instead',
                      icon: RdIcons.check,
                      kind: RdButtonKind.ghost,
                      onPressed: () async {
                        await ref
                            .read(bridgeProvider)
                            .setDefaultLibraryRoot(r.id);
                        ref.invalidate(defaultLibraryRootProvider);
                      },
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// Android: RetroArch's save folder when it needs attention (P11).
class _RetroArchLine extends ConsumerWidget {
  const _RetroArchLine();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final check = ref.watch(retroarchCheckProvider).value;
    if (check == null ||
        check.status is RetroArchSaveStatus_NotNeeded ||
        check.status is RetroArchSaveStatus_NotInstalled) {
      return const SizedBox.shrink();
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: RetroArchSavesCard(check: check),
    );
  }
}
