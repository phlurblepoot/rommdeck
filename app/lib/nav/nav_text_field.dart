import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../keyboard/keyboard_layout.dart';
import '../l10n/l10n.dart';
import '../keyboard/on_screen_keyboard.dart';
import '../theme/tokens.dart';
import '../widgets/rd_icon_view.dart';
import 'input_mode.dart';
import 'nav_widgets.dart';

/// A text field that takes part in spatial navigation. Moving onto it only
/// highlights it; Confirm (A / Enter) starts typing, and Escape, Up or Down
/// leave it. Tapping it types straight away.
///
/// How text comes in depends on the input in use (design 05 §5.6,
/// `InputModes`): with a controller, RommDeck's on-screen keyboard opens
/// over the bottom of this field's screen; with a physical keyboard the
/// field takes the keys; with touch the system keyboard (IME) appears.
class NavTextField extends StatefulWidget {
  const NavTextField({
    super.key,
    required this.id,
    required this.controller,
    this.hint,
    this.icon,
    this.label,
    this.group,
    this.onChanged,
    this.onSubmitted,
    this.autofocus = false,
    this.editOnStart = false,
    this.obscure = false,
    this.keyboardType,
    this.textStyle,
    this.suggestions,
  });

  final String id;
  final TextEditingController controller;
  final String? hint;
  final IconData? icon;

  /// Shown in the status bar while focused, and above the on-screen
  /// keyboard.
  final String? label;
  final String? group;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;

  /// Takes nav focus when its page opens.
  final bool autofocus;

  /// Also starts typing when its page opens (the on-screen keyboard opens
  /// with a controller).
  final bool editOnStart;
  final bool obscure;

  /// `TextInputType.url` gives the on-screen keyboard `/` and `:` keys
  /// and address snippets.
  final TextInputType? keyboardType;
  final TextStyle? textStyle;

  /// The on-screen keyboard's suggestion row (recent searches), read each
  /// time it opens. Address fields get snippets when this is null.
  final FutureOr<List<OskSuggestion>> Function()? suggestions;

  @override
  State<NavTextField> createState() => NavTextFieldState();
}

class NavTextFieldState extends State<NavTextField> {
  final FocusNode _focus = FocusNode(debugLabel: 'NavTextField');
  bool _keyboardOpen = false;

  bool get _url => widget.keyboardType == TextInputType.url;

  @override
  void initState() {
    super.initState();
    _focus.addListener(_onFocus);
    if (widget.editOnStart) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && InputModes.controller) unawaited(edit());
      });
    }
  }

  @override
  void dispose() {
    _focus.removeListener(_onFocus);
    _focus.dispose();
    super.dispose();
  }

  /// With a controller, the field never holds keyboard focus: the
  /// on-screen keyboard opens instead (Confirm on the field focuses it).
  void _onFocus() {
    if (_focus.hasFocus && InputModes.controller && !_keyboardOpen) {
      _focus.unfocus();
      unawaited(edit());
    }
  }

  /// Start typing: the on-screen keyboard with a controller, else the
  /// field itself (physical keyboard or the system IME).
  Future<void> edit() async {
    if (!InputModes.controller) {
      _focus.requestFocus();
      return;
    }
    if (_keyboardOpen) return;
    _keyboardOpen = true;
    final suggestions =
        await widget.suggestions?.call() ??
        (_url ? kUrlSnippets : const <OskSuggestion>[]);
    if (!mounted) {
      _keyboardOpen = false;
      return;
    }
    final result = await showOnScreenKeyboard(
      context,
      controller: widget.controller,
      label: widget.label ?? widget.hint,
      obscure: widget.obscure,
      variant: _url ? OskVariant.url : OskVariant.text,
      suggestions: suggestions,
      onChanged: widget.onChanged,
    );
    _keyboardOpen = false;
    if (!mounted) return;
    switch (result) {
      case OskResult.submitted:
        widget.onSubmitted?.call(widget.controller.text);
      case OskResult.handedOff:
        // A physical key was typed: carry on with the physical keyboard.
        InputModes.note(InputMode.keyboard);
        _focus.requestFocus();
        widget.controller.selection = TextSelection.collapsed(
          offset: widget.controller.text.length,
        );
      case OskResult.closed:
        break;
    }
  }

  void _submit(String value) {
    _focus.unfocus();
    widget.onSubmitted?.call(value);
  }

  @override
  Widget build(BuildContext context) {
    return NavFocusable(
      id: widget.id,
      group: widget.group,
      label: widget.label ?? widget.hint,
      confirmLabel: context.l10n.hintType,
      onConfirm: widget.onSubmitted == null
          ? null
          : () => _submit(widget.controller.text),
      textFocus: _focus,
      autofocus: widget.autofocus || widget.editOnStart,
      raise: false,
      focusScale: 1.0,
      handleTaps: false,
      radius: context.radii.md,
      child: ValueListenableBuilder<InputMode>(
        valueListenable: InputModes.current,
        builder: (context, mode, _) => TextField(
          controller: widget.controller,
          focusNode: _focus,
          autofocus: widget.editOnStart && mode != InputMode.controller,
          obscureText: widget.obscure,
          // With a controller the system keyboard must not flash up.
          keyboardType: mode == InputMode.controller
              ? TextInputType.none
              : widget.keyboardType,
          style: widget.textStyle ?? context.text.titleMedium,
          onChanged: widget.onChanged,
          onSubmitted: _submit,
          textInputAction: TextInputAction.done,
          decoration: InputDecoration(
            hintText: widget.hint,
            prefixIcon: widget.icon == null
                ? null
                : RdIconView(widget.icon, color: context.rd.textMuted),
          ),
        ),
      ),
    );
  }
}

/// Opens the on-screen keyboard (or focuses) the [NavTextField] under
/// [key], for pages that start typing from a button.
Future<void> editNavTextField(GlobalKey<NavTextFieldState> key) async =>
    key.currentState?.edit();
