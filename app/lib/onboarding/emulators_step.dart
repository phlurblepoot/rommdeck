import 'dart:async';
import 'dart:io' show Platform;

import 'package:file_selector_platform_interface/file_selector_platform_interface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'step_parts.dart';

/// Let the user pick an emulator's program with the OS file dialog
/// (desktop "Locate…").
Future<void> locateEmulator(WidgetRef ref, EmulatorInfo emu) async {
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

/// RetroArch's save-folder check, read whenever something shows it.
final retroarchCheckProvider = FutureProvider.autoDispose<RetroArchCheckInfo>(
  (ref) => ref.watch(bridgeProvider).retroarchCheck(),
);

/// Step 5: the players RommDeck found, Rescan, and Locate on desktop. On
/// Android, the check that RetroArch keeps saves where RommDeck can read
/// them (design 04 §4.4, proposal P11), with the steps to move them.
///
/// Also opened from Settings → Emulators ([standalone]).
class EmulatorsStep extends ConsumerStatefulWidget {
  const EmulatorsStep({
    super.key,
    required this.onDone,
    this.standalone = false,
  });

  final VoidCallback onDone;
  final bool standalone;

  @override
  ConsumerState<EmulatorsStep> createState() => _EmulatorsStepState();
}

class _EmulatorsStepState extends ConsumerState<EmulatorsStep> {
  bool _scanning = false;

  Future<void> _rescan() async {
    setState(() => _scanning = true);
    try {
      await ref.read(bridgeProvider).rescanEmulators();
      ref
        ..invalidate(settingsProvider)
        ..invalidate(retroarchCheckProvider);
    } finally {
      if (mounted) setState(() => _scanning = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final settings = ref.watch(settingsProvider);
    final emulators = settings.value?.emulators ?? const <EmulatorInfo>[];
    final installed = emulators.where((e) => e.installed).toList();
    final missing = emulators.where((e) => !e.installed).toList();
    final desktop = ref.read(platformServicesProvider).hasFolderPicker;
    final retroarch = ref.watch(retroarchCheckProvider).value;
    final showRetroarch =
        retroarch != null &&
        retroarch.status is! RetroArchSaveStatus_NotNeeded &&
        retroarch.status is! RetroArchSaveStatus_NotInstalled;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(
          'Your emulators',
          installed.isEmpty
              ? 'RommDeck found no emulators yet. Install one (RetroArch plays '
                    'most systems), then Rescan.'
              : 'RommDeck found ${installed.length == 1 ? 'one player' : '${installed.length} players'}. '
                    'It picks the right one for each game; you can change '
                    'that per platform later.',
          icon: RdIcons.gamepad,
        ),
        const SizedBox(height: RdSpace.xl),
        if (settings.isLoading && emulators.isEmpty)
          const Center(child: CircularProgressIndicator(strokeWidth: 3))
        else
          StepCard(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final e in installed) _EmulatorLine(emu: e),
                if (missing.isNotEmpty) ...[
                  if (installed.isNotEmpty) const SizedBox(height: RdSpace.sm),
                  Text(
                    'Not found: ${missing.map((e) => e.name).join(', ')}',
                    style: context.text.bodyMedium?.copyWith(
                      color: c.textMuted,
                    ),
                  ),
                ],
              ],
            ),
          ),
        if (showRetroarch) ...[
          const SizedBox(height: RdSpace.lg),
          RetroArchSavesCard(check: retroarch),
        ],
        StepButtons(
          busy: _scanning,
          children: [
            RdButton(
              id: 'rescan',
              label: 'Rescan',
              icon: RdIcons.refresh,
              kind: RdButtonKind.ghost,
              onPressed: _scanning ? null : _rescan,
            ),
            if (desktop)
              for (final e in missing.take(2))
                RdButton(
                  id: 'locate:${e.id}',
                  label: 'Locate ${e.name}…',
                  icon: RdIcons.folderOpen,
                  kind: RdButtonKind.ghost,
                  onPressed: () => locateEmulator(ref, e),
                ),
            RdButton(
              id: 'emulators-done',
              label: widget.standalone ? 'Done' : 'Continue',
              icon: widget.standalone ? RdIcons.check : RdIcons.forward,
              kind: RdButtonKind.primary,
              large: true,
              autofocus: true,
              onPressed: widget.onDone,
            ),
          ],
        ),
      ],
    );
  }
}

class _EmulatorLine extends StatelessWidget {
  const _EmulatorLine({required this.emu});

  final EmulatorInfo emu;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: RdSpace.xs),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              RdIconView(RdIcons.checkCircle, color: c.success, size: 20),
              const SizedBox(width: RdSpace.sm),
              Text(emu.name, style: context.text.titleMedium),
              if (emu.location != null) ...[
                const SizedBox(width: RdSpace.md),
                Expanded(
                  child: Text(
                    emu.location!,
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ],
          ),
          if (emu.platforms.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(left: 28, top: RdSpace.xs),
              child: Wrap(
                spacing: 6,
                runSpacing: 6,
                children: [
                  for (final p in emu.platforms.take(8)) InfoChip(p),
                  if (emu.platforms.length > 8)
                    InfoChip('+${emu.platforms.length - 8}'),
                ],
              ),
            ),
          for (final issue in emu.issues)
            StepMessage(issue, tone: StepTone.warning),
        ],
      ),
    );
  }
}

/// Android: where RetroArch keeps saves, and how to move them to shared
/// storage when RommDeck cannot read them (P11).
class RetroArchSavesCard extends ConsumerStatefulWidget {
  const RetroArchSavesCard({super.key, required this.check});

  final RetroArchCheckInfo check;

  @override
  ConsumerState<RetroArchSavesCard> createState() => _RetroArchSavesCardState();
}

class _RetroArchSavesCardState extends ConsumerState<RetroArchSavesCard> {
  bool _busy = false;
  String? _error;

  Future<void> _confirm() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref.read(bridgeProvider).retroarchConfirmSaves();
      ref.invalidate(retroarchCheckProvider);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final check = widget.check;
    final saves = check.suggestedSaves ?? '/storage/emulated/0/RetroArch/saves';
    final states =
        check.suggestedStates ?? '/storage/emulated/0/RetroArch/states';
    final (
      String title,
      String? body,
      StepTone tone,
      bool guide,
    ) = switch (check.status) {
      RetroArchSaveStatus_Shared() => (
        'RetroArch keeps saves where RommDeck can sync them',
        check.savesDir,
        StepTone.success,
        false,
      ),
      RetroArchSaveStatus_Confirmed() => (
        'RetroArch saves to $saves',
        'RommDeck can read it, so your saves will sync.',
        StepTone.success,
        false,
      ),
      RetroArchSaveStatus_Private() => (
        'RetroArch keeps saves where other apps can\'t read them',
        'They are in ${check.savesDir ?? 'Android/data'}, which Android '
            'keeps private to RetroArch, so RommDeck can\'t sync them.',
        StepTone.warning,
        true,
      ),
      RetroArchSaveStatus_Unreadable(:final reason) => (
        'RommDeck can\'t read RetroArch\'s save folder',
        reason,
        StepTone.warning,
        true,
      ),
      _ => (
        'Where does RetroArch keep saves?',
        'RommDeck can\'t read RetroArch\'s settings, so it can\'t tell. '
            'Newer RetroArch builds keep saves in Android/data, where '
            'other apps can\'t read them.',
        StepTone.warning,
        true,
      ),
    };
    Widget stepLine(int n, String text) => Padding(
      padding: const EdgeInsets.only(top: RdSpace.xs),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 24,
            child: Text('$n.', style: context.text.bodyMedium),
          ),
          Expanded(child: Text(text, style: context.text.bodyMedium)),
        ],
      ),
    );
    return StepCard(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              RdIconView(
                guide ? RdIcons.warning : RdIcons.checkCircle,
                color: guide ? c.warning : c.success,
              ),
              const SizedBox(width: RdSpace.sm),
              Expanded(
                child: Text(
                  title,
                  key: const ValueKey('retroarch-status'),
                  style: context.text.titleMedium,
                ),
              ),
            ],
          ),
          if (body != null)
            StepMessage(body, tone: guide ? StepTone.info : tone),
          if (guide) ...[
            const SizedBox(height: RdSpace.sm),
            stepLine(1, 'Open RetroArch.'),
            stepLine(2, 'Settings → Directory → Save Files: choose $saves.'),
            stepLine(3, 'Settings → Directory → Save States: choose $states.'),
            stepLine(4, 'Come back here and choose "I\'ve set it".'),
            StepMessage(_error),
            Align(
              alignment: Alignment.centerRight,
              child: Padding(
                padding: const EdgeInsets.only(top: RdSpace.md),
                child: Wrap(
                  spacing: RdSpace.md,
                  children: [
                    RdButton(
                      id: 'retroarch-recheck',
                      label: 'Check again',
                      icon: RdIcons.refresh,
                      kind: RdButtonKind.ghost,
                      onPressed: () => ref.invalidate(retroarchCheckProvider),
                    ),
                    RdButton(
                      id: 'retroarch-confirm',
                      label: 'I\'ve set it',
                      icon: RdIcons.check,
                      onPressed: _busy ? null : _confirm,
                    ),
                  ],
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
