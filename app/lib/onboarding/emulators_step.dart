import 'dart:async';
import 'dart:io' show Platform;

import 'package:file_selector_platform_interface/file_selector_platform_interface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'step_parts.dart';

/// Let the user pick an emulator's program with the OS file dialog
/// (desktop "Locate…").
Future<void> locateEmulator(
  BuildContext context,
  WidgetRef ref,
  EmulatorInfo emu,
) async {
  final l = context.l10n;
  final file = await FileSelectorPlatform.instance.openFile(
    confirmButtonText: l.emulatorsUseProgram,
    acceptedTypeGroups: [
      if (Platform.isWindows)
        XTypeGroup(label: l.emulatorsPrograms, extensions: const ['exe'])
      else
        XTypeGroup(label: l.emulatorsPrograms),
    ],
  );
  if (file == null) return;
  final toast = ref.read(toastProvider.notifier);
  try {
    await ref.read(bridgeProvider).setEmulatorLocation(emu.id, file.path);
    ref.invalidate(settingsProvider);
    toast.showText(
      NoticeLevel.success,
      (l) => l.emulatorsLocated(emu.name, file.path),
    );
  } catch (e) {
    toast.showText(
      NoticeLevel.error,
      (l) => l.emulatorsLocateFailed(describeError(e)),
    );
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
          context.l10n.emulatorsTitle,
          installed.isEmpty
              ? context.l10n.emulatorsNoneFound
              : context.l10n.emulatorsFound(installed.length),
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
                    context.l10n.emulatorsNotFound(
                      missing
                          .map((e) => e.name)
                          .join(context.l10n.infoListSeparator),
                    ),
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
              label: context.l10n.emulatorsRescan,
              icon: RdIcons.refresh,
              kind: RdButtonKind.ghost,
              onPressed: _scanning ? null : _rescan,
            ),
            if (desktop)
              for (final e in missing.take(2))
                RdButton(
                  id: 'locate:${e.id}',
                  label: context.l10n.emulatorsLocate(e.name),
                  icon: RdIcons.folderOpen,
                  kind: RdButtonKind.ghost,
                  onPressed: () => locateEmulator(context, ref, e),
                ),
            RdButton(
              id: 'emulators-done',
              label: widget.standalone
                  ? context.l10n.homeEditDone
                  : context.l10n.commonContinue,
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
      if (mounted) setState(() => _error = describeError(e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final check = widget.check;
    // Android paths, the same in every language.
    const defaultSaves = '/storage/emulated/0/RetroArch/saves';
    const defaultStates = '/storage/emulated/0/RetroArch/states';
    final saves = check.suggestedSaves ?? defaultSaves;
    final states = check.suggestedStates ?? defaultStates;
    final (
      String title,
      String? body,
      StepTone tone,
      bool guide,
    ) = switch (check.status) {
      RetroArchSaveStatus_Shared() => (
        l.retroarchShared,
        check.savesDir,
        StepTone.success,
        false,
      ),
      RetroArchSaveStatus_Confirmed() => (
        l.retroarchSavesTo(saves),
        l.retroarchConfirmed,
        StepTone.success,
        false,
      ),
      RetroArchSaveStatus_Private() => (
        l.retroarchPrivate,
        l.retroarchPrivateBody(check.savesDir ?? 'Android/data'),
        StepTone.warning,
        true,
      ),
      RetroArchSaveStatus_Unreadable(:final reason) => (
        l.retroarchUnreadable,
        reason,
        StepTone.warning,
        true,
      ),
      _ => (l.retroarchUnknown, l.retroarchUnknownBody, StepTone.warning, true),
    };
    Widget stepLine(int n, String text) => Padding(
      padding: const EdgeInsets.only(top: RdSpace.xs),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 24,
            child: Text(
              l.retroarchStepNumber(n),
              style: context.text.bodyMedium,
            ),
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
            stepLine(1, l.retroarchStep1),
            stepLine(2, l.retroarchStep2(saves)),
            stepLine(3, l.retroarchStep3(states)),
            stepLine(4, l.retroarchStep4(l.retroarchIveSetIt)),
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
                      label: l.retroarchCheckAgain,
                      icon: RdIcons.refresh,
                      kind: RdButtonKind.ghost,
                      onPressed: () => ref.invalidate(retroarchCheckProvider),
                    ),
                    RdButton(
                      id: 'retroarch-confirm',
                      label: l.retroarchIveSetIt,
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
