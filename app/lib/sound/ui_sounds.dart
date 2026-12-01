import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../theme/appearance.dart';
import 'sound_gate.dart';
import 'sound_player.dart';
import 'ui_sound.dart';

export 'ui_sound.dart';

/// The audio output. Overridden in tests with a fake.
final soundPlayerProvider = Provider<SoundPlayer>((ref) => SoloudSoundPlayer());

/// RommDeck's UI sounds (design 07 §7.2, 05 §5.5): the one place that
/// decides what plays, so a theme can bring its own files (Milestone 5)
/// without touching the widgets that make sounds.
///
/// - **What:** each event's file comes from the theme tokens
///   (`ThemeTokens.sounds`); RommDeck's own are `assets/sounds/<event>.wav`.
///   An event without a file is silent.
/// - **When:** sounds are off until the user turns them on in Settings →
///   Sound and music (a first run is quiet). Navigation reports its moves,
///   confirms and backs ([NavController.sounds]); tabs and folders come from
///   the shell's page stack, and launches, notices, conflicts and finished
///   downloads from the core's events. Edit modes call [play]. [SoundGate]
///   keeps it to one sound per input and thins fast repeats.
/// - **How:** the files are preloaded when sounds are on and play on the
///   audio thread ([SoundPlayer]). The output closes after [idleAfter]
///   without a sound and while a game runs (the game owns the speakers),
///   and opens again for the next sound.
class UiSounds {
  UiSounds(
    this._player, {
    SoundGate? gate,
    this.idleAfter = const Duration(minutes: 2),
  }) : _gate = gate ?? SoundGate();

  final SoundPlayer _player;
  final SoundGate _gate;
  final Duration idleAfter;

  /// The longest a sound may wait for the output to open; later, it is
  /// dropped rather than heard late.
  static const lateness = Duration(milliseconds: 250);

  /// After the output fails to open (no audio device), sounds stay silent
  /// this long before it is tried again, so a device without audio does not
  /// pay for an attempt on every move.
  static const retryAfter = Duration(seconds: 30);

  bool _enabled = false;
  double _volume = 0.6;
  Map<UiSound, String> _files = const {};
  bool _gameRunning = false;
  Timer? _idle;
  Future<void>? _starting;
  DateTime? _failedAt;
  bool _disposed = false;

  bool get enabled => _enabled;
  double get volume => _volume;

  /// Applies the user's preferences and the theme's files.
  void configure({
    required bool enabled,
    required double volume,
    required Map<UiSound, String> files,
  }) {
    final filesChanged = !mapEquals(files, _files);
    final wasEnabled = _enabled;
    _volume = volume.clamp(0.0, 1.0);
    _files = files;
    if (enabled == wasEnabled && !filesChanged) return;
    _enabled = enabled;
    _failedAt = null;
    if (!enabled) {
      if (wasEnabled) _close();
    } else if (!_gameRunning) {
      // Turned on, or the theme's files changed: (re)load them.
      unawaited(_open());
    }
  }

  /// Plays [sound] if sounds are on. A [generic] sound (navigation's own
  /// confirm or back) gives way to a specific one made by the same input.
  void play(UiSound sound, {bool generic = false}) {
    if (!_enabled || _gameRunning || _disposed) return;
    if (!_files.containsKey(sound)) return;
    if (!_gate.allow(sound, generic: generic)) return;
    _armIdle();
    if (_player.ready) {
      _player.play(sound, _volume);
      return;
    }
    final failed = _failedAt;
    if (failed != null && DateTime.now().difference(failed) < retryAfter) {
      return;
    }
    final asked = DateTime.now();
    unawaited(
      _open().then((_) {
        final late = DateTime.now().difference(asked) > lateness;
        if (!late && _enabled && !_gameRunning && _player.ready) {
          _player.play(sound, _volume);
        }
      }),
    );
  }

  /// Navigation's report of what a command did.
  void navigation(UiSound sound, {required bool generic}) =>
      play(sound, generic: generic);

  /// A game started or ended. The launch sound plays, then the output closes
  /// until the game ends.
  void gameRunning(bool running) {
    if (running == _gameRunning) return;
    if (running) {
      play(UiSound.launch);
      _gameRunning = true;
      _idle?.cancel();
      _idle = Timer(const Duration(milliseconds: 1500), _close);
    } else {
      _gameRunning = false;
    }
  }

  /// The shell's page stack changed: tabs and folders.
  void shellChanged(ShellState? before, ShellState after) {
    if (before == null) return;
    if (before.tab != after.tab) {
      play(UiSound.tab);
      return;
    }
    final was = before.stacks[before.tab]!;
    final now = after.stacks[after.tab]!;
    bool folder(ShellRoute r) => r is GamesRoute;
    if (now.length > was.length && folder(now.last)) {
      play(UiSound.folderOpen);
    } else if (now.length < was.length && folder(was.last)) {
      play(UiSound.folderClose);
    } else if (now.length == was.length &&
        now.last != was.last &&
        folder(now.last)) {
      play(UiSound.folderOpen);
    }
  }

  /// The core's events that sound.
  void event(AppEvent event) {
    switch (event) {
      case AppEvent_Notice(:final level):
        play(level == NoticeLevel.error ? UiSound.error : UiSound.notification);
      case AppEvent_ConflictDetected():
        play(UiSound.conflict);
      case AppEvent_DownloadFinished():
        play(UiSound.downloadDone);
      default:
        break;
    }
  }

  /// The sync state changed: a sync that ends with everything synced sounds.
  void syncChanged(SyncState? before, SyncState after) {
    if (before == SyncState.syncing && after == SyncState.synced) {
      play(UiSound.syncDone);
    }
  }

  Future<void> _open() {
    return _starting ??= _player.start(_files).whenComplete(() {
      _starting = null;
      _failedAt = _player.ready ? null : DateTime.now();
    });
  }

  void _armIdle() {
    _idle?.cancel();
    _idle = Timer(idleAfter, _close);
  }

  void _close() {
    _idle?.cancel();
    _idle = null;
    unawaited(_player.stop());
  }

  void dispose() {
    _disposed = true;
    _close();
  }
}

/// Each event's file as the player loads it: RommDeck's own (and the
/// built-in looks') from the app's assets, a theme pack's from its folder.
Map<UiSound, String> soundFiles(List<SoundToken> tokens) {
  final out = <UiSound, String>{};
  for (final t in tokens) {
    final sound = UiSound.byEvent(t.event);
    final file = t.file;
    if (sound == null || file == null || file.isEmpty) continue;
    final absolute = file.startsWith('/') || file.contains(':\\');
    out[sound] = absolute ? file : 'assets/sounds/$file';
  }
  return out;
}

/// The app's UI sounds, wired to the preferences, the theme, navigation,
/// the shell and the core's events. The app root watches it.
final uiSoundsProvider = Provider<UiSounds>((ref) {
  final sounds = UiSounds(ref.watch(soundPlayerProvider));
  ref.onDispose(sounds.dispose);

  ref.listen(appearanceProvider, (_, a) {
    sounds.configure(
      enabled: a.prefs.sounds,
      volume: a.prefs.soundVolume,
      files: soundFiles(a.light.sounds),
    );
  }, fireImmediately: true);

  final nav = ref.watch(navControllerProvider);
  nav.sounds = sounds.navigation;
  ref.onDispose(() {
    if (nav.sounds == sounds.navigation) nav.sounds = null;
  });

  ref.listen(shellProvider, sounds.shellChanged);
  ref.listen(statusProvider.select((s) => s.sync_), sounds.syncChanged);
  ref.listen(
    sessionProvider.select((s) => s != null),
    (_, running) => sounds.gameRunning(running),
  );
  final events = ref.watch(bridgeProvider).events().listen(sounds.event);
  ref.onDispose(events.cancel);
  return sounds;
});
