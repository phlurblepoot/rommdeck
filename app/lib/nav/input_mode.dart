import 'package:material_ui/material_ui.dart';

import '../core/config.dart';

/// What the user is driving RommDeck with right now (design 05 §5.6): it
/// decides how a text field takes text. With a controller, RommDeck's own
/// on-screen keyboard opens; with a physical keyboard, the field takes
/// keys; with touch, the system's keyboard (IME) appears.
enum InputMode {
  /// A gamepad: the Rust input hub's navigation events, or a game button
  /// key Flutter saw.
  controller,

  /// A physical keyboard.
  keyboard,

  /// Touch or a mouse.
  pointer,
}

/// The input mode, updated by whatever input arrives last: the event
/// router (gamepad navigation from the core), the keyboard listener and
/// pointer presses (`nav/input.dart`).
class InputModes {
  InputModes._();

  /// Pointer until something else is used: a desktop starts with mouse
  /// and keyboard, and a handheld's first button press switches.
  static final ValueNotifier<InputMode> current = ValueNotifier(
    _pinned ?? InputMode.pointer,
  );

  /// `ROMMDECK_INPUT_MODE` (screenshots): the mode never changes.
  static final InputMode? _pinned = InputMode.values
      .where((m) => m.name == kInputModeOverride)
      .firstOrNull;

  static InputMode get mode => current.value;

  static bool get controller => current.value == InputMode.controller;

  static void note(InputMode mode) {
    if (_pinned == null && current.value != mode) current.value = mode;
  }
}
