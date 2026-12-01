import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'input_mode.dart';
import 'nav_widgets.dart';

/// Development keyboard map (design 05 §5.6). Gamepads normally arrive through
/// the Rust input hub as `AppEvent.nav`; Flutter's game-button keys are mapped
/// too for desktops without the hub.
NavCommand? commandForKey(LogicalKeyboardKey key) {
  return _keyMap[key];
}

final Map<LogicalKeyboardKey, NavCommand> _keyMap = {
  LogicalKeyboardKey.arrowUp: NavCommand.up,
  LogicalKeyboardKey.arrowDown: NavCommand.down,
  LogicalKeyboardKey.arrowLeft: NavCommand.left,
  LogicalKeyboardKey.arrowRight: NavCommand.right,
  LogicalKeyboardKey.enter: NavCommand.confirm,
  LogicalKeyboardKey.numpadEnter: NavCommand.confirm,
  LogicalKeyboardKey.escape: NavCommand.back,
  LogicalKeyboardKey.backspace: NavCommand.back,
  LogicalKeyboardKey.keyQ: NavCommand.tabPrev,
  LogicalKeyboardKey.keyE: NavCommand.tabNext,
  LogicalKeyboardKey.keyX: NavCommand.options,
  LogicalKeyboardKey.keyY: NavCommand.search,
  LogicalKeyboardKey.slash: NavCommand.search,
  // The shell's panels (05 §5.1): Z and C for LT and RT, M for Start.
  LogicalKeyboardKey.keyZ: NavCommand.panelLeft,
  LogicalKeyboardKey.keyC: NavCommand.panelRight,
  LogicalKeyboardKey.keyM: NavCommand.start,
  LogicalKeyboardKey.gameButtonA: NavCommand.confirm,
  LogicalKeyboardKey.gameButtonB: NavCommand.back,
  LogicalKeyboardKey.gameButtonX: NavCommand.options,
  LogicalKeyboardKey.gameButtonY: NavCommand.search,
  LogicalKeyboardKey.gameButtonLeft1: NavCommand.tabPrev,
  LogicalKeyboardKey.gameButtonRight1: NavCommand.tabNext,
  LogicalKeyboardKey.gameButtonLeft2: NavCommand.panelLeft,
  LogicalKeyboardKey.gameButtonRight2: NavCommand.panelRight,
  LogicalKeyboardKey.gameButtonStart: NavCommand.start,
  LogicalKeyboardKey.gameButtonSelect: NavCommand.select,
  // The quick menu (Select, the "View" button) and letter jumps (L3/R3).
  LogicalKeyboardKey.keyV: NavCommand.select,
  LogicalKeyboardKey.bracketLeft: NavCommand.letterPrev,
  LogicalKeyboardKey.bracketRight: NavCommand.letterNext,
  LogicalKeyboardKey.gameButtonThumbLeft: NavCommand.letterPrev,
  LogicalKeyboardKey.gameButtonThumbRight: NavCommand.letterNext,
};

/// Keys a focused text field keeps for itself (everything except leaving it).
bool _textFieldOwns(NavCommand c) =>
    c != NavCommand.up && c != NavCommand.down && c != NavCommand.back;

/// Sits above the navigator and turns key presses into [NavCommand]s.
///
/// Key events bubble here from whatever has Flutter focus. Nav keys are
/// consumed so Flutter's own focus traversal never runs; a focused text field
/// keeps its typing keys, and Escape or Up/Down leave it.
class NavKeyboardListener extends StatelessWidget {
  const NavKeyboardListener({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final controller = NavRoot.of(context);
    return Focus(
      autofocus: true,
      canRequestFocus: true,
      skipTraversal: true,
      onKeyEvent: (node, event) {
        if (event is KeyUpEvent) return KeyEventResult.ignored;
        InputModes.note(
          _isGameButton(event.logicalKey)
              ? InputMode.controller
              : InputMode.keyboard,
        );
        final command = commandForKey(event.logicalKey);
        if (command == null) return KeyEventResult.ignored;
        final repeat = event is KeyRepeatEvent;
        if (repeat && command.direction == null) return KeyEventResult.handled;
        if (NavController.isEditingText) {
          // Escape leaves the field; Backspace and letters type.
          if (event.logicalKey == LogicalKeyboardKey.backspace) {
            return KeyEventResult.ignored;
          }
          if (_textFieldOwns(command) || _isTypingKey(event.logicalKey)) {
            return KeyEventResult.ignored;
          }
        }
        controller.handle(command);
        return KeyEventResult.handled;
      },
      // Touch and mouse presses switch text entry to the system keyboard.
      child: Listener(
        behavior: HitTestBehavior.translucent,
        onPointerDown: (_) => InputModes.note(InputMode.pointer),
        child: child,
      ),
    );
  }

  static bool _isGameButton(LogicalKeyboardKey key) =>
      key.keyId >= LogicalKeyboardKey.gameButton1.keyId &&
      key.keyId <= LogicalKeyboardKey.gameButtonZ.keyId;

  static bool _isTypingKey(LogicalKeyboardKey key) =>
      key == LogicalKeyboardKey.keyQ ||
      key == LogicalKeyboardKey.keyE ||
      key == LogicalKeyboardKey.keyX ||
      key == LogicalKeyboardKey.keyY ||
      key == LogicalKeyboardKey.slash;
}
