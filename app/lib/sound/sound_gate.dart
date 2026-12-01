import 'ui_sound.dart';

/// Decides which requested sounds play (design 07 §7.2, 05 §5.9), so one
/// input makes one sound and fast repeats do not rattle:
///
/// - `navigate` plays at most every [navigateGap]: a held d-pad repeats
///   every 60 ms, so about every other step clicks;
/// - a *generic* sound (the navigation's own confirm or back) is dropped
///   when another sound started less than [followGap] ago: the input's
///   specific sound (a folder opening, a tab, a toggle) already played;
/// - the same sound twice within [repeatGap] plays once (one change
///   reported twice).
class SoundGate {
  SoundGate({DateTime Function()? clock}) : _clock = clock ?? DateTime.now;

  static const navigateGap = Duration(milliseconds: 90);
  static const followGap = Duration(milliseconds: 60);
  static const repeatGap = Duration(milliseconds: 40);

  final DateTime Function() _clock;
  DateTime? _lastAny;
  final Map<UiSound, DateTime> _last = {};

  /// Whether [sound] should play now; when it should, it counts as played.
  bool allow(UiSound sound, {bool generic = false}) {
    final now = _clock();
    bool within(DateTime? t, Duration gap) =>
        t != null && now.difference(t) < gap;
    if (generic && within(_lastAny, followGap)) return false;
    final gap = sound == UiSound.navigate ? navigateGap : repeatGap;
    if (within(_last[sound], gap)) return false;
    _last[sound] = now;
    _lastAny = now;
    return true;
  }
}
