import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_text_field.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'step_parts.dart';

/// `romm.local:8080/` → `https://romm.local:8080`. The core tries HTTPS,
/// then plain HTTP when nothing answers on HTTPS.
String normalizeServerUrl(String raw) {
  var url = raw.trim();
  if (url.isEmpty) return url;
  if (!url.contains('://')) url = 'https://$url';
  while (url.endsWith('/')) {
    url = url.substring(0, url.length - 1);
  }
  return url;
}

/// Step 2: the server's address, typed (the on-screen keyboard has `/`,
/// `:` and address snippets) or pasted, then checked: it must answer like
/// RomM 5.4 or newer.
class ServerStep extends ConsumerStatefulWidget {
  const ServerStep({super.key, required this.onChecked, this.initialUrl});

  final void Function(String url, ServerCheck check) onChecked;
  final String? initialUrl;

  @override
  ConsumerState<ServerStep> createState() => _ServerStepState();
}

class _ServerStepState extends ConsumerState<ServerStep> {
  late final TextEditingController _url = TextEditingController(
    text:
        widget.initialUrl ??
        ref.read(statusProvider).serverUrl ??
        (kDemoMode ? 'https://romm.example' : ''),
  );
  bool _busy = false;
  String? _error;
  ServerCheck? _check;

  @override
  void dispose() {
    _url.dispose();
    super.dispose();
  }

  Future<void> _paste() async {
    final data = await Clipboard.getData(Clipboard.kTextPlain);
    final text = data?.text?.trim();
    if (text == null || text.isEmpty) {
      setState(() => _error = context.l10n.serverClipboardEmpty);
      return;
    }
    _url.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: text.length),
    );
    setState(() => _error = null);
  }

  Future<void> _continue() async {
    final url = normalizeServerUrl(_url.text);
    if (url.isEmpty) {
      setState(() => _error = context.l10n.serverTypeAddress);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
      _check = null;
    });
    try {
      final check = await ref.read(bridgeProvider).pairCheckServer(url);
      if (!mounted) return;
      setState(() {
        _busy = false;
        _check = check;
        if (!check.supported) {
          // The core decides (`supported`); the words are the UI's.
          _error = context.l10n.serverTooOld(check.version);
        }
      });
      if (check.supported) {
        widget.onChecked(check.url.isEmpty ? url : check.url, check);
      }
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _error = context.l10n.serverUnreachable(url, describeError(e));
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(
          context.l10n.serverTitle,
          context.l10n.serverIntro,
          icon: RdIcons.server,
        ),
        const SizedBox(height: RdSpace.xl),
        NavTextField(
          id: 'url',
          controller: _url,
          hint: context.l10n.serverHint,
          label: context.l10n.serverAddress,
          icon: RdIcons.server,
          keyboardType: TextInputType.url,
          autofocus: true,
          onSubmitted: (_) => _continue(),
        ),
        StepMessage(_error),
        if (_check != null && _check!.supported)
          StepMessage(
            context.l10n.serverAnswered(_check!.version),
            tone: StepTone.success,
          ),
        StepButtons(
          busy: _busy,
          children: [
            RdButton(
              id: 'paste',
              label: context.l10n.serverPaste,
              icon: RdIcons.link,
              kind: RdButtonKind.ghost,
              onPressed: _busy ? null : _paste,
            ),
            RdButton(
              id: 'continue',
              label: context.l10n.commonContinue,
              icon: RdIcons.forward,
              kind: RdButtonKind.primary,
              large: true,
              onPressed: _busy ? null : _continue,
            ),
          ],
        ),
      ],
    );
  }
}
