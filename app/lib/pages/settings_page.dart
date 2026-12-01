import 'dart:io' show Platform;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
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
    final l = context.l10n;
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
            Text(l.tabSettings, style: context.text.headlineMedium),
            const SizedBox(height: RdSpace.lg),
            SectionHeader(l.settingsServerAndAccount),
            _Card(
              navId: 'server',
              label: l.settingsServer,
              child: Column(
                children: [
                  _Fact(
                    l.settingsServer,
                    s.serverUrl ?? status.serverUrl ?? l.settingsNotConnected,
                    icon: RdIcons.server,
                  ),
                  _Fact(
                    l.settingsRommVersion,
                    status.serverVersion ?? l.formatUnknown,
                    icon: RdIcons.info,
                  ),
                  _Fact(
                    l.settingsSignedInAs,
                    s.username ?? status.username ?? '—',
                    icon: RdIcons.user,
                  ),
                  _Fact(
                    l.conflictThisDevice,
                    s.deviceName ?? '—',
                    icon: RdIcons.devices,
                  ),
                  _Fact(
                    l.settingsConnection,
                    status.online ? l.settingsOnline : l.syncStateOffline,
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
                    label: l.renameTitle,
                    icon: RdIcons.devices,
                    onPressed: () => showRenameDevice(
                      context,
                      ref,
                      current: s.deviceName ?? '',
                    ),
                  ),
                  RdButton(
                    id: 'change-server',
                    label: l.settingsChangeServer,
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
                label: l.signOutConfirm,
                icon: RdIcons.logout,
                kind: RdButtonKind.danger,
                onPressed: () => _signOut(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(l.settingsLibraryFolders),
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
                    label: l.settingsChooseDownloadFolder,
                    icon: RdIcons.folderOpen,
                    onPressed: () async {
                      await showLibrarySetup(context);
                      ref.invalidate(defaultLibraryRootProvider);
                    },
                  ),
                  RdButton(
                    id: 'add-root',
                    label: l.settingsAddFolder,
                    icon: RdIcons.folderAdd,
                    onPressed: () => _addRoot(context, ref),
                  ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(
              l.settingsEmulators,
              trailing: l.settingsEmulatorsFound(
                s.emulators.where((e) => e.installed).length,
              ),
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
                    label: l.settingsEmulatorSetup,
                    icon: RdIcons.gamepad,
                    onPressed: () => showEmulatorSetup(context),
                  ),
                  RdButton(
                    id: 'rescan',
                    label: l.emulatorsRescan,
                    icon: RdIcons.refresh,
                    onPressed: () async {
                      await ref.read(bridgeProvider).rescanEmulators();
                      ref.invalidate(settingsProvider);
                      ref
                          .read(toastProvider.notifier)
                          .showText(
                            NoticeLevel.success,
                            (l) => l.settingsEmulatorsRescanned,
                          );
                    },
                  ),
                  // Desktop: point at an emulator RommDeck did not find.
                  if (_isDesktop)
                    for (final emu in s.emulators)
                      RdButton(
                        id: 'locate:${emu.id}',
                        label: l.emulatorsLocate(emu.name),
                        icon: RdIcons.folderOpen,
                        onPressed: () => locateEmulator(context, ref, emu),
                      ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(l.settingsLanguage),
            _Card(
              navId: 'language',
              label: l.settingsLanguage,
              focusable: false,
              child: Wrap(
                spacing: RdSpace.lg,
                runSpacing: RdSpace.sm,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  const LanguagePicker(idPrefix: 'settings-language'),
                  Text(
                    l.settingsLanguageNote,
                    style: context.text.bodySmall?.copyWith(
                      color: context.rd.textMuted,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(l.settingsAppearance),
            _Card(
              navId: 'appearance',
              label: l.settingsAppearance,
              focusable: false,
              child: const AppearanceSettings(),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(l.settingsSound),
            _Card(
              navId: 'sound',
              label: l.settingsSound,
              focusable: false,
              child: const SoundSettings(),
            ),
            const SizedBox(height: RdSpace.xl),
            SectionHeader(l.helpAbout),
            _Card(
              navId: 'about',
              label: l.settingsAboutRommDeck,
              child: Column(
                children: [
                  // A long press on the version shows frame times too.
                  GestureDetector(
                    onLongPress: () =>
                        ref.read(frameTimesOnProvider.notifier).toggle(),
                    child: _Fact(
                      l.settingsVersion,
                      kAppVersion,
                      icon: RdIcons.tag,
                    ),
                  ),
                  _Fact(
                    l.settingsMode,
                    status.demoMode || kDemoMode
                        ? l.settingsModeDemo
                        : l.settingsModeConnected,
                    icon: RdIcons.science,
                  ),
                  _Fact(
                    l.settingsLicence,
                    l.settingsLicenceValue,
                    icon: RdIcons.licence,
                  ),
                  _Fact(
                    l.settingsBuiltWith,
                    l.settingsBuiltWithValue,
                    icon: RdIcons.tool,
                  ),
                ],
              ),
            ),
            Align(
              alignment: Alignment.centerLeft,
              child: RdButton(
                id: 'export-diagnostics',
                label: l.settingsExportDiagnostics,
                icon: RdIcons.bug,
                onPressed: () => _exportDiagnostics(context, ref),
              ),
            ),
            const SizedBox(height: RdSpace.sm),
            Text(
              l.settingsExportDiagnosticsNote,
              style: context.text.bodySmall?.copyWith(
                color: context.rd.textMuted,
              ),
            ),
            const SizedBox(height: RdSpace.lg),
            Align(
              alignment: Alignment.centerLeft,
              child: RdToggleChip(
                id: 'frame-times',
                label: l.settingsShowFrameTimes,
                icon: RdIcons.chart,
                selected: ref.watch(frameTimesOnProvider),
                onChanged: ref.read(frameTimesOnProvider.notifier).set,
              ),
            ),
            const SizedBox(height: RdSpace.sm),
            Text(
              l.settingsShowFrameTimesNote,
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
    final l = context.l10n;
    try {
      final String? folder;
      if (platform.hasFolderPicker) {
        folder = await platform.pickFolder(
          confirmButtonText: l.settingsSaveHere,
        );
        if (folder == null) return; // Cancelled.
      } else {
        folder = await bridge.androidExportFolder(
          allFilesAccess: await platform.hasAllFilesAccess() ?? false,
          appFilesDir: await platform.appFilesFolder(),
        );
      }
      if (folder == null) {
        toast.showText(
          NoticeLevel.error,
          (l) => l.errorCouldNotExportDiagnostics(l.errorNoSharedStorage),
        );
        return;
      }
      final path = await bridge.exportDiagnostics(folder);
      if (!context.mounted) {
        toast.showText(
          NoticeLevel.success,
          (l) => l.settingsDiagnosticsSavedTo(path),
        );
        return;
      }
      await infoDialog(
        context,
        scopeId: 'dialog/diagnostics',
        title: l.settingsDiagnosticsSaved,
        icon: RdIcons.bug,
        message: l.settingsDiagnosticsSavedMessage(path),
      );
    } catch (e) {
      toast.showText(
        NoticeLevel.error,
        (l) => l.errorCouldNotExportDiagnostics(describeError(e)),
      );
    }
  }

  Future<void> _signOut(BuildContext context, WidgetRef ref) async {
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

  Future<void> _addRoot(BuildContext context, WidgetRef ref) async {
    final container = ProviderScope.containerOf(context, listen: false);
    final l = context.l10n;
    final path = await showTextPrompt(
      context,
      scopeId: 'dialog/add-root',
      title: l.settingsAddRootTitle,
      icon: RdIcons.folderAdd,
      fieldIcon: RdIcons.folder,
      message: l.settingsAddRootMessage,
      label: l.homeFolder,
      hint: l.settingsAddRootHint,
      confirmLabel: l.settingsAdd,
      keyboardType: TextInputType.url,
    );
    if (path == null || path.trim().isEmpty) return;
    try {
      await container.read(bridgeProvider).addLibraryRoot(path.trim());
      container.invalidate(settingsProvider);
      container
          .read(toastProvider.notifier)
          .showText(NoticeLevel.success, (l) => l.settingsAdded(path));
    } catch (e) {
      container
          .read(toastProvider.notifier)
          .showText(
            NoticeLevel.error,
            (l) => l.errorCouldNotAddFolder(describeError(e)),
          );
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
              // A card of facts: screen readers read what is in it.
              excludeChildSemantics: false,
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
      child: MergeSemantics(
        child: Row(
          children: [
            if (icon != null) ...[
              RdIconView(icon, size: 18, color: c.textFaint),
              const SizedBox(width: RdSpace.md),
            ],
            SizedBox(
              // Grows with the text scale (05 §5.10).
              width: MediaQuery.textScalerOf(context).scale(150),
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
                emu.installed
                    ? context.l10n.installInstalled
                    : context.l10n.settingsNotInstalled,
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
                    context.l10n.settingsNewDownloadsGoTo(current.path),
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
                      label: context.l10n.settingsUseInstead(r.path),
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
