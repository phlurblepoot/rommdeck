import 'package:material_ui/material_ui.dart';

// Milestone 1's constant tokens. Do not use them in new code: read
// `context.rd`, `context.tokens`, `context.radii` and `context.motion`,
// which come from the active theme and the user's preferences (07 §7.2).
//
// They are kept, with the M1 values, only so that code not yet moved to
// the bridge tokens still compiles (lib/pages/home_page.dart, which the
// Home work of Milestone 2 replaces). Delete this file once nothing
// imports these names.

/// M1's accent colours. Use `context.rd.accent` and friends.
abstract final class RdAccent {
  static const blue = Color(0xFF3D6BFF);
  static const orchid = Color(0xFFA95CFF);
  static const coral = Color(0xFFFF6B8B);
  static const primary = blue;
  static const gradient = LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [blue, orchid, coral],
    stops: [0.0, 0.55, 1.0],
  );
}

/// M1's radii. Use `context.radii`.
abstract final class RdRadius {
  static const xs = 6.0;
  static const sm = 10.0;
  static const md = 16.0;
  static const lg = 22.0;
  static const xl = 30.0;
  static const pill = 999.0;
}

/// M1's motion at 1× speed. Use `context.motion`, which follows the
/// global speed setting.
abstract final class RdMotion {
  static const fast = Duration(milliseconds: 120);
  static const medium = Duration(milliseconds: 220);
  static const slow = Duration(milliseconds: 360);
  static const heroFade = Duration(milliseconds: 400);
  static const curve = Curves.easeOutCubic;
  static const focusScale = 1.08;
}
