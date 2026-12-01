import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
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
      setState(() => _error = 'The clipboard has no text to paste.');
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
      setState(() => _error = 'Type the address of your RomM server.');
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
          _error =
              check.message ??
              'RomM ${check.version} is too old. RommDeck needs RomM 5.4 or '
                  'newer.';
        }
      });
      if (check.supported) {
        widget.onChecked(check.url.isEmpty ? url : check.url, check);
      }
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _error =
            'Could not reach $url. Check the address, and that the server '
            'is running and this device is on its network.\n$e';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        const StepTitle(
          'Your RomM server',
          'Type the address you use to open RomM in a browser, or paste it.',
          icon: RdIcons.server,
        ),
        const SizedBox(height: RdSpace.xl),
        NavTextField(
          id: 'url',
          controller: _url,
          hint: 'https://romm.example.com',
          label: 'Server address',
          icon: RdIcons.server,
          keyboardType: TextInputType.url,
          autofocus: true,
          onSubmitted: (_) => _continue(),
        ),
        StepMessage(_error),
        if (_check != null && _check!.supported)
          StepMessage(
            'RomM ${_check!.version} answered.',
            tone: StepTone.success,
          ),
        StepButtons(
          busy: _busy,
          children: [
            RdButton(
              id: 'paste',
              label: 'Paste',
              icon: RdIcons.link,
              kind: RdButtonKind.ghost,
              onPressed: _busy ? null : _paste,
            ),
            RdButton(
              id: 'continue',
              label: 'Continue',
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
