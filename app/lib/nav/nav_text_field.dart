import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';
import 'nav_widgets.dart';
import '../widgets/rd_icon_view.dart';

/// A text field that takes part in spatial navigation. Moving onto it only
/// highlights it; Confirm (A / Enter) starts typing, and Escape, Up or Down
/// leave it. Tapping it types straight away.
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
  });

  final String id;
  final TextEditingController controller;
  final String? hint;
  final IconData? icon;

  /// Shown in the status bar while focused.
  final String? label;
  final String? group;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;

  /// Takes nav focus when its page opens.
  final bool autofocus;

  /// Also starts typing when its page opens.
  final bool editOnStart;
  final bool obscure;
  final TextInputType? keyboardType;
  final TextStyle? textStyle;

  @override
  State<NavTextField> createState() => _NavTextFieldState();
}

class _NavTextFieldState extends State<NavTextField> {
  final FocusNode _focus = FocusNode(debugLabel: 'NavTextField');

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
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
      confirmLabel: 'Type',
      onConfirm: widget.onSubmitted == null
          ? null
          : () => _submit(widget.controller.text),
      textFocus: _focus,
      autofocus: widget.autofocus || widget.editOnStart,
      raise: false,
      focusScale: 1.0,
      handleTaps: false,
      radius: context.radii.md,
      child: TextField(
        controller: widget.controller,
        focusNode: _focus,
        autofocus: widget.editOnStart,
        obscureText: widget.obscure,
        keyboardType: widget.keyboardType,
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
    );
  }
}
