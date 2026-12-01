import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'setup_dialogs.dart' show showTextPrompt;
import 'step_parts.dart';

/// Step 4: where games are downloaded (design 02 §2.5). The core proposes
/// the OS default (Android: `/storage/emulated/0/RommDeck/Library`, which
/// needs all-files access) and checks any folder: RommDeck can write there,
/// emulators can read it (never an app's private storage), and how much
/// space is free. Desktop picks another folder with the OS dialog; Android,
/// which has no folder picker, takes a typed path (an SD card, say).
///
/// Also opened from Settings → Library folders ([standalone]).
class LibraryStep extends ConsumerStatefulWidget {
  const LibraryStep({super.key, required this.onDone, this.standalone = false});

  final VoidCallback onDone;
  final bool standalone;

  @override
  ConsumerState<LibraryStep> createState() => _LibraryStepState();
}

class _LibraryStepState extends ConsumerState<LibraryStep> {
  RootCheckInfo? _check;
  bool? _access;
  bool _busy = false;
  String? _error;
  late final AppLifecycleListener _lifecycle;

  @override
  void initState() {
    super.initState();
    // Coming back from Android's "All files access" screen checks again.
    _lifecycle = AppLifecycleListener(onResume: _recheck);
    unawaited(_load());
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final access = await ref
          .read(platformServicesProvider)
          .hasAllFilesAccess();
      final check = await ref
          .read(bridgeProvider)
          .libraryRootProposal(allFilesAccess: access);
      if (!mounted) return;
      setState(() {
        _access = access;
        _check = check;
      });
    } catch (e) {
      if (mounted) setState(() => _error = 'Could not check the folder: $e');
    }
  }

  Future<void> _recheck([String? path]) async {
    final target = path ?? _check?.path;
    if (target == null) return _load();
    try {
      final access = await ref
          .read(platformServicesProvider)
          .hasAllFilesAccess();
      final check = await ref
          .read(bridgeProvider)
          .checkLibraryRoot(target, allFilesAccess: access);
      if (!mounted) return;
      setState(() {
        _access = access;
        _check = check;
        _error = null;
      });
    } catch (e) {
      if (mounted) setState(() => _error = 'Could not check the folder: $e');
    }
  }

  Future<void> _allowAccess() async {
    await ref.read(platformServicesProvider).requestAllFilesAccess();
    await _recheck();
  }

  Future<void> _chooseOther() async {
    final platform = ref.read(platformServicesProvider);
    String? path;
    if (platform.hasFolderPicker) {
      path = await platform.pickFolder(confirmButtonText: 'Use this folder');
    } else {
      path = await _typePath();
    }
    if (path == null || path.trim().isEmpty) return;
    await _recheck(path.trim());
  }

  /// Android has no folder picker: type a path (the keyboard opens with a
  /// controller).
  Future<String?> _typePath() => showTextPrompt(
    context,
    scopeId: 'dialog/library-path',
    title: 'Another folder',
    icon: RdIcons.sdCard,
    fieldIcon: RdIcons.folder,
    message:
        'Type the folder\'s full path, for example on an SD card: '
        '/storage/1234-ABCD/Games. It must be in shared storage, where '
        'emulators can open games.',
    label: 'Folder',
    hint: '/storage/…',
    confirmLabel: 'Check',
    initial: _check?.path ?? '',
    keyboardType: TextInputType.url,
  );

  Future<void> _use() async {
    final check = _check;
    if (check == null) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref
          .read(bridgeProvider)
          .useLibraryRoot(check.path, allFilesAccess: _access);
      ref.invalidate(settingsProvider);
      if (!mounted) return;
      setState(() => _busy = false);
      widget.onDone();
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = '$e';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final check = _check;
    final platform = ref.read(platformServicesProvider);
    final android = !platform.hasFolderPicker;
    final needsAccess = check?.problem == RootProblemKind.needsAccess;
    final card = StepCard(
      child: check == null
          ? const Padding(
              padding: EdgeInsets.all(RdSpace.lg),
              child: Center(child: CircularProgressIndicator(strokeWidth: 3)),
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    RdIconView(
                      RdIcons.folderOpen,
                      color: c.accentColor,
                      size: 28,
                    ),
                    const SizedBox(width: RdSpace.md),
                    Expanded(
                      child: SelectableText(
                        check.path,
                        key: const ValueKey('library-path'),
                        style: context.text.titleMedium,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: RdSpace.sm),
                Wrap(
                  spacing: RdSpace.lg,
                  runSpacing: RdSpace.xs,
                  children: [
                    if (check.freeBytes != null)
                      Text(
                        '${formatBytes(check.freeBytes!)} free',
                        style: context.text.bodyMedium?.copyWith(
                          color: c.textMuted,
                        ),
                      ),
                    if (check.isDefault)
                      Text(
                        'New downloads go here now',
                        style: context.text.bodyMedium?.copyWith(
                          color: c.textMuted,
                        ),
                      ),
                    if (!check.exists && check.problem == null)
                      Text(
                        'RommDeck creates it',
                        style: context.text.bodyMedium?.copyWith(
                          color: c.textMuted,
                        ),
                      ),
                  ],
                ),
                if (check.problem == null)
                  const StepMessage(
                    'RommDeck can write here, and your emulators can open '
                    'games from here.',
                    tone: StepTone.success,
                  )
                else
                  StepMessage(
                    check.message,
                    tone: needsAccess ? StepTone.warning : StepTone.error,
                  ),
                if (check.lowSpace)
                  const StepMessage(
                    'Little space is left on this drive: big games may not '
                    'fit.',
                    tone: StepTone.warning,
                  ),
              ],
            ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(
          'Where should games go?',
          android
              ? 'RommDeck keeps downloaded games in shared storage, so your '
                    'emulators can open them. You can add folders on an SD '
                    'card later in Settings.'
              : 'Games download into this folder. You can add more folders '
                    'later in Settings.',
          icon: RdIcons.folder,
        ),
        const SizedBox(height: RdSpace.xl),
        card,
        StepMessage(_error),
        StepButtons(
          busy: _busy,
          children: [
            RdButton(
              id: 'choose-folder',
              label: android
                  ? 'Type another folder…'
                  : 'Choose another folder…',
              icon: android ? RdIcons.sdCard : RdIcons.folderOpen,
              kind: RdButtonKind.ghost,
              onPressed: _busy ? null : _chooseOther,
            ),
            if (needsAccess)
              RdButton(
                id: 'allow-access',
                label: 'Allow access',
                icon: RdIcons.key,
                kind: RdButtonKind.primary,
                large: true,
                autofocus: true,
                onPressed: _allowAccess,
              )
            else
              RdButton(
                id: 'use-folder',
                label: widget.standalone
                    ? 'Use for new downloads'
                    : 'Use this folder',
                icon: RdIcons.check,
                kind: RdButtonKind.primary,
                large: true,
                autofocus: true,
                onPressed: _busy || check == null || check.problem != null
                    ? null
                    : _use,
              ),
          ],
        ),
      ],
    );
  }
}
