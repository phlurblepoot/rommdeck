import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../shell/bottom_bar.dart' show ButtonHint, ButtonHints;
import '../theme/tokens.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';
import 'keyboard_layout.dart';

/// How a keyboard session ended.
enum OskResult {
  /// Done (the Done key, Start, or Enter).
  submitted,

  /// Closed without submitting (B on an empty field, or a tap outside).
  closed,

  /// A physical key was typed: the field takes over with the physical
  /// keyboard.
  handedOff,
}

/// Opens RommDeck's on-screen keyboard over the bottom of the screen
/// (design 05 §5.6) to edit [controller]. It opens on the display that
/// shows the field, because it is part of that surface's widget tree.
///
/// Controls (Xbox names; the Nintendo layout swaps as everywhere):
/// - **D-pad / stick**: move between keys; every edge wraps around.
/// - **A**: press the key. **B**: backspace; on an empty field, close.
/// - **X**: space. **Y**: shift (twice: caps lock).
/// - **Select**: letters ⇄ symbols. **Start**: Done.
/// - **LB / RB**: move the text cursor; **L3 / R3**: to the start or end.
///
/// A physical key typed while it is open closes it and hands the field to
/// the physical keyboard ([OskResult.handedOff]). Touch and mouse can tap
/// the keys too.
Future<OskResult> showOnScreenKeyboard(
  BuildContext context, {
  required TextEditingController controller,
  String? label,
  bool obscure = false,
  OskVariant variant = OskVariant.text,
  List<OskSuggestion> suggestions = const [],
  ValueChanged<String>? onChanged,
}) async {
  // The cursor goes to the end, so typing continues the text (a desktop
  // text field that was focused for a moment may have selected it all).
  controller.selection = TextSelection.collapsed(
    offset: controller.text.length,
  );
  final navigator = Navigator.of(context, rootNavigator: true);
  final result = await showGeneralDialog<OskResult>(
    context: navigator.context,
    barrierDismissible: true,
    barrierLabel: context.l10n.oskClose,
    barrierColor: context.rd.scrim.withValues(alpha: context.rd.scrim.a * 0.35),
    transitionDuration: context.motion.medium,
    pageBuilder: (dialogContext, _, _) => OnScreenKeyboard(
      controller: controller,
      label: label,
      obscure: obscure,
      variant: variant,
      suggestions: suggestions,
      onChanged: onChanged,
      onClose: (r) {
        if (Navigator.of(dialogContext).canPop()) {
          Navigator.of(dialogContext).pop(r);
        }
      },
    ),
    transitionBuilder: (context, animation, _, child) {
      final curved = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInCubic,
      );
      return FadeTransition(
        opacity: animation,
        child: SlideTransition(
          position: Tween(
            begin: context.reduceMotion ? Offset.zero : const Offset(0, 0.12),
            end: Offset.zero,
          ).animate(curved),
          child: child,
        ),
      );
    },
  );
  return result ?? OskResult.closed;
}

/// The keyboard panel. Use [showOnScreenKeyboard]; this is public for
/// tests.
class OnScreenKeyboard extends StatefulWidget {
  const OnScreenKeyboard({
    super.key,
    required this.controller,
    required this.onClose,
    this.label,
    this.obscure = false,
    this.variant = OskVariant.text,
    this.suggestions = const [],
    this.onChanged,
  });

  final TextEditingController controller;
  final ValueChanged<OskResult> onClose;
  final String? label;
  final bool obscure;
  final OskVariant variant;
  final List<OskSuggestion> suggestions;
  final ValueChanged<String>? onChanged;

  @override
  State<OnScreenKeyboard> createState() => _OnScreenKeyboardState();
}

class _OnScreenKeyboardState extends State<OnScreenKeyboard> {
  OskPage _page = OskPage.letters;
  bool _shift = false;
  bool _caps = false;
  late OskPos _pos = _start;
  final FocusNode _keys = FocusNode(debugLabel: 'OnScreenKeyboard');

  bool get _hasSuggestions => widget.suggestions.isNotEmpty;
  int get _offset => _hasSuggestions ? 1 : 0;
  OskPos get _start =>
      OskPos(OskLayout.start.row + _offset, OskLayout.start.col);

  List<List<OskKey>> get _rows =>
      OskLayout.rows(_page, variant: widget.variant);

  OskGrid get _grid =>
      OskGrid.of(_rows, suggestions: widget.suggestions.length);

  bool get _upper => _shift || _caps;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onText);
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onText);
    _keys.dispose();
    super.dispose();
  }

  void _onText() {
    if (mounted) setState(() {});
  }

  void _apply(OskEdit edit) {
    final c = widget.controller;
    final changed = edit.text != c.text;
    c.value = TextEditingValue(
      text: edit.text,
      selection: TextSelection.collapsed(offset: edit.cursor),
    );
    if (changed) widget.onChanged?.call(edit.text);
  }

  TextSelection get _sel {
    final s = widget.controller.selection;
    final len = widget.controller.text.length;
    return s.isValid ? s : TextSelection.collapsed(offset: len);
  }

  void _type(String s) {
    final sel = _sel;
    _apply(OskEdit.insert(widget.controller.text, sel.start, sel.end, s));
    if (_shift && !_caps) setState(() => _shift = false);
  }

  void _backspace() {
    final sel = _sel;
    _apply(OskEdit.backspace(widget.controller.text, sel.start, sel.end));
  }

  void _moveCursor(int delta, {bool toEnd = false}) {
    final len = widget.controller.text.length;
    final at = toEnd
        ? (delta < 0 ? 0 : len)
        : (_sel.extentOffset + delta).clamp(0, len);
    widget.controller.selection = TextSelection.collapsed(offset: at);
  }

  void _toggleShift() => setState(() {
    if (_caps) {
      _caps = false;
      _shift = false;
    } else if (_shift) {
      _caps = true;
    } else {
      _shift = true;
    }
  });

  void _togglePage() => setState(() {
    _page = _page == OskPage.letters ? OskPage.symbols : OskPage.letters;
    _pos = _grid.clamp(_pos);
  });

  void _press(OskPos pos) {
    if (_hasSuggestions && pos.row == 0) {
      final s = widget.suggestions[pos.col];
      if (s.replace) {
        _apply(OskEdit(s.text, s.text.length));
      } else {
        _type(s.text);
      }
      return;
    }
    final key = _rows[pos.row - _offset][pos.col];
    switch (key.kind) {
      case OskKeyKind.char:
        _type(key.text(shifted: _upper));
      case OskKeyKind.shift:
        _toggleShift();
      case OskKeyKind.page:
        _togglePage();
      case OskKeyKind.space:
        _type(' ');
      case OskKeyKind.backspace:
        _backspace();
      case OskKeyKind.done:
        widget.onClose(OskResult.submitted);
    }
  }

  bool _onCommand(NavCommand command) {
    final dir = command.direction;
    if (dir != null) {
      setState(() => _pos = _grid.move(_pos, dir));
      return true;
    }
    switch (command) {
      case NavCommand.confirm:
        _press(_pos);
      case NavCommand.back:
        if (widget.controller.text.isEmpty) {
          widget.onClose(OskResult.closed);
        } else {
          _backspace();
        }
      case NavCommand.options:
        _type(' ');
      case NavCommand.search:
        _toggleShift();
      case NavCommand.select:
        _togglePage();
      case NavCommand.start:
        widget.onClose(OskResult.submitted);
      case NavCommand.tabPrev:
        _moveCursor(-1);
      case NavCommand.tabNext:
        _moveCursor(1);
      case NavCommand.letterPrev:
        _moveCursor(-1, toEnd: true);
      case NavCommand.letterNext:
        _moveCursor(1, toEnd: true);
      default:
        break;
    }
    // The keyboard owns every button while open.
    return true;
  }

  /// A physical keyboard: printable keys hand the field over; Enter is
  /// Done. Everything else goes on to the nav keys (arrows move, Escape
  /// and Backspace go back).
  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    // A pinned input mode (screenshots under Xvfb) drives the keyboard with
    // keys standing in for buttons: Enter is A then.
    if (event is KeyUpEvent || kInputModeOverride.isNotEmpty) {
      return KeyEventResult.ignored;
    }
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.numpadEnter) {
      widget.onClose(OskResult.submitted);
      return KeyEventResult.handled;
    }
    final ch = event.character;
    if (ch != null && ch.isNotEmpty && ch.codeUnitAt(0) >= 0x20) {
      _type(ch);
      widget.onClose(OskResult.handedOff);
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final width = MediaQuery.sizeOf(context).width;
    final compact = width < 700;
    return NavScope(
      scopeId: 'dialog/keyboard',
      modal: true,
      remember: false,
      onCommand: _onCommand,
      child: Focus(
        focusNode: _keys,
        autofocus: true,
        onKeyEvent: _onKey,
        child: SafeArea(
          child: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: EdgeInsets.all(compact ? RdSpace.sm : RdSpace.lg),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 960),
                child: GlassPanel(
                  strong: true,
                  radius: context.radii.xl,
                  padding: EdgeInsets.all(compact ? RdSpace.sm : RdSpace.lg),
                  child: Material(
                    type: MaterialType.transparency,
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        _Preview(
                          label: widget.label,
                          controller: widget.controller,
                          obscure: widget.obscure,
                        ),
                        const SizedBox(height: RdSpace.md),
                        if (_hasSuggestions) ...[
                          _SuggestionRow(
                            suggestions: widget.suggestions,
                            focused: _pos.row == 0 ? _pos.col : null,
                            onTap: (i) => _tap(OskPos(0, i)),
                          ),
                          const SizedBox(height: RdSpace.sm),
                        ],
                        for (var r = 0; r < _rows.length; r++)
                          Padding(
                            padding: const EdgeInsets.only(top: RdSpace.xs),
                            child: _KeyRow(
                              keys: _rows[r],
                              upper: _upper,
                              caps: _caps,
                              page: _page,
                              compact: compact,
                              focused: _pos.row == r + _offset
                                  ? _pos.col
                                  : null,
                              onTap: (i) => _tap(OskPos(r + _offset, i)),
                            ),
                          ),
                        const SizedBox(height: RdSpace.md),
                        Wrap(
                          alignment: WrapAlignment.center,
                          children: [
                            ButtonHints(
                              compact: compact,
                              hints: [
                                ButtonHint(
                                  NavCommand.confirm,
                                  context.l10n.hintType,
                                ),
                                ButtonHint(
                                  NavCommand.back,
                                  context.l10n.oskDelete,
                                ),
                                ButtonHint(
                                  NavCommand.options,
                                  context.l10n.oskSpace,
                                ),
                                ButtonHint(
                                  NavCommand.search,
                                  context.l10n.oskShift,
                                ),
                                ButtonHint(
                                  NavCommand.select,
                                  context.l10n.oskSymbols,
                                ),
                                ButtonHint(
                                  NavCommand.start,
                                  context.l10n.oskDone,
                                ),
                              ],
                            ),
                          ],
                        ),
                        if (!compact)
                          Padding(
                            padding: const EdgeInsets.only(top: RdSpace.xs),
                            child: Text(
                              context.l10n.oskCursorHint,
                              textAlign: TextAlign.center,
                              style: context.text.bodySmall?.copyWith(
                                color: c.textFaint,
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  void _tap(OskPos pos) {
    setState(() => _pos = pos);
    _press(pos);
  }
}

/// The text being typed, with its cursor, so it shows even when the
/// keyboard covers the field.
class _Preview extends StatelessWidget {
  const _Preview({
    required this.label,
    required this.controller,
    required this.obscure,
  });

  final String? label;
  final TextEditingController controller;
  final bool obscure;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final text = controller.text;
    final shown = obscure ? '•' * text.length : text;
    final sel = controller.selection;
    final at = (sel.isValid ? sel.extentOffset : text.length).clamp(
      0,
      shown.length,
    );
    final style = context.text.titleLarge;
    final l = context.l10n;
    // Screen readers hear the field's name and what has been typed (a
    // count for a password), as it changes.
    return Semantics(
      container: true,
      liveRegion: true,
      textField: true,
      label: label ?? l.oskField,
      value: obscure ? l.oskHiddenCharacters(text.length) : text,
      excludeSemantics: true,
      child: Container(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.lg,
          vertical: RdSpace.md,
        ),
        decoration: BoxDecoration(
          color: c.chip,
          borderRadius: BorderRadius.circular(context.radii.md),
        ),
        child: Row(
          children: [
            RdIconView(RdIcons.keyboard, color: c.textMuted, size: 22),
            const SizedBox(width: RdSpace.md),
            if (label != null) ...[
              Text(
                label!,
                style: context.text.bodyMedium?.copyWith(color: c.textMuted),
              ),
              const SizedBox(width: RdSpace.md),
            ],
            Expanded(
              child: Text.rich(
                key: const ValueKey('osk-preview'),
                TextSpan(
                  children: [
                    TextSpan(text: shown.substring(0, at)),
                    WidgetSpan(
                      alignment: PlaceholderAlignment.middle,
                      child: Container(
                        width: 2,
                        height: (style?.fontSize ?? 22) * 1.1,
                        color: c.accentColor,
                      ),
                    ),
                    TextSpan(text: shown.substring(at)),
                  ],
                ),
                style: style,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SuggestionRow extends StatelessWidget {
  const _SuggestionRow({
    required this.suggestions,
    required this.focused,
    required this.onTap,
  });

  final List<OskSuggestion> suggestions;
  final int? focused;
  final ValueChanged<int> onTap;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        for (var i = 0; i < suggestions.length; i++)
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 2),
              child: _KeyCap(
                focused: focused == i,
                height: 40,
                onTap: () => onTap(i),
                semanticLabel: suggestions[i].label,
                tone: _Tone.suggestion,
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    if (suggestions[i].replace) ...[
                      RdIconView(
                        RdIcons.history,
                        size: 16,
                        color: context.rd.textMuted,
                      ),
                      const SizedBox(width: RdSpace.xs),
                    ],
                    Flexible(
                      child: Text(
                        suggestions[i].label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.bodyMedium,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _KeyRow extends StatelessWidget {
  const _KeyRow({
    required this.keys,
    required this.upper,
    required this.caps,
    required this.page,
    required this.compact,
    required this.focused,
    required this.onTap,
  });

  final List<OskKey> keys;
  final bool upper;
  final bool caps;
  final OskPage page;
  final bool compact;
  final int? focused;
  final ValueChanged<int> onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final height = compact ? 44.0 : 52.0;
    final text = (compact ? context.text.titleMedium : context.text.titleLarge)
        ?.copyWith(fontWeight: FontWeight.w600);
    final small = context.text.labelLarge;
    final l = context.l10n;
    return Row(
      children: [
        for (var i = 0; i < keys.length; i++)
          Expanded(
            flex: (keys[i].width * 10).round(),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 2),
              child: _KeyCap(
                key: ValueKey('osk-key-${_id(keys[i])}'),
                focused: focused == i,
                height: height,
                onTap: () => onTap(i),
                // What a screen reader says for the key.
                semanticLabel: switch (keys[i].kind) {
                  OskKeyKind.char => keys[i].text(shifted: upper),
                  OskKeyKind.shift => caps ? l.oskCapsLock : l.oskShift,
                  OskKeyKind.page =>
                    page == OskPage.letters ? l.oskSymbols : l.oskLetters,
                  OskKeyKind.space => l.oskSpace,
                  OskKeyKind.backspace => l.oskDelete,
                  OskKeyKind.done => l.oskDone,
                },
                toggled: keys[i].kind == OskKeyKind.shift ? upper : null,
                tone: switch (keys[i].kind) {
                  OskKeyKind.done => _Tone.accent,
                  OskKeyKind.char || OskKeyKind.space => _Tone.key,
                  OskKeyKind.shift when upper => _Tone.active,
                  _ => _Tone.special,
                },
                child: switch (keys[i].kind) {
                  OskKeyKind.char => Text(
                    keys[i].text(shifted: upper),
                    style: text,
                  ),
                  OskKeyKind.shift => Text(
                    caps
                        ? l.oskKeyCaps
                        : (upper ? l.oskKeyShifted : l.oskKeyLower),
                    style: small,
                  ),
                  OskKeyKind.page => Text(
                    page == OskPage.letters ? l.oskKeySymbols : l.oskKeyCaps,
                    style: small,
                  ),
                  OskKeyKind.space => Text(
                    l.oskKeySpace,
                    style: small?.copyWith(color: c.textMuted),
                  ),
                  OskKeyKind.backspace => RdIconView(
                    RdIcons.back,
                    size: 22,
                    color: c.text,
                  ),
                  OskKeyKind.done => Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      RdIconView(RdIcons.check, size: 20, color: c.onAccent),
                      if (!compact) ...[
                        const SizedBox(width: RdSpace.xs),
                        Text(
                          l.oskDone,
                          style: small?.copyWith(color: c.onAccent),
                        ),
                      ],
                    ],
                  ),
                },
              ),
            ),
          ),
      ],
    );
  }

  static String _id(OskKey k) => switch (k.kind) {
    OskKeyKind.char => k.lower,
    OskKeyKind.shift => 'shift',
    OskKeyKind.page => 'page',
    OskKeyKind.space => 'space',
    OskKeyKind.backspace => 'backspace',
    OskKeyKind.done => 'done',
  };
}

enum _Tone { key, special, active, accent, suggestion }

/// One key: a rounded cap, raised with the focus ring when focused.
class _KeyCap extends StatelessWidget {
  const _KeyCap({
    super.key,
    required this.focused,
    required this.height,
    required this.onTap,
    required this.tone,
    required this.semanticLabel,
    required this.child,
    this.toggled,
  });

  final bool focused;
  final double height;
  final VoidCallback onTap;
  final _Tone tone;
  final Widget child;

  /// The key for screen readers: its character or what it does.
  final String semanticLabel;

  /// Shift: on or off.
  final bool? toggled;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final radius = BorderRadius.circular(context.radii.sm);
    final (Color? fill, Gradient? gradient) = switch (tone) {
      _Tone.key => (c.glassFillStrong.withValues(alpha: 0.9), null),
      _Tone.special => (c.chip, null),
      _Tone.suggestion => (c.chip, null),
      _Tone.active => (c.accentColor.withValues(alpha: 0.25), null),
      _Tone.accent => (null, c.accent),
    };
    final scale = focused && !context.reduceMotion
        ? context.tokens.focus.scale
        : 1.0;
    return Semantics(
      container: true,
      button: toggled == null ? true : null,
      toggled: toggled,
      label: semanticLabel,
      focused: focused,
      excludeSemantics: true,
      onTap: onTap,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: AnimatedScale(
          scale: scale,
          duration: context.motion.fast,
          curve: Curves.easeOutBack,
          child: AnimatedContainer(
            duration: context.motion.fast,
            height: height,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: fill,
              gradient: gradient,
              borderRadius: radius,
              border: focused
                  ? Border.all(
                      color: c.focus.colors.first,
                      width: context.tokens.focus.width,
                    )
                  : Border.all(color: c.tileBorder.withValues(alpha: 0.4)),
              boxShadow: focused
                  ? [
                      BoxShadow(
                        color: c.focusGlow,
                        blurRadius: context.tokens.focus.glowRadius,
                      ),
                    ]
                  : null,
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}
