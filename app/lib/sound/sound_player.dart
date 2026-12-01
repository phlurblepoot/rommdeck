import 'dart:io' show File;

import 'package:flutter/foundation.dart';
import 'package:flutter_soloud/flutter_soloud.dart';

import 'ui_sound.dart';

/// Plays preloaded UI sounds. [UiSounds] decides what and when; tests use a
/// fake.
abstract interface class SoundPlayer {
  /// Opens the audio output and loads [files] (each sound's asset key, or
  /// an absolute path for a theme's own file). Loading the same files again
  /// is cheap.
  Future<void> start(Map<UiSound, String> files);

  /// Started and loaded: [play] makes sound.
  bool get ready;

  /// Plays [sound] at [volume] (0–1) without waiting for it.
  void play(UiSound sound, double volume);

  /// Closes the audio output and frees the sounds.
  Future<void> stop();
}

/// [SoundPlayer] on SoLoud (flutter_soloud): sounds are decoded into memory
/// once and mixed on SoLoud's audio thread, so [play] costs one FFI call on
/// the UI thread. The output runs at 48 kHz (the sounds' rate, so nothing
/// is resampled) with a 512-frame mix buffer, about 11 ms, and SoLoud's
/// low-latency profile (AAudio on Android).
class SoloudSoundPlayer implements SoundPlayer {
  final Map<UiSound, AudioSource> _sources = {};
  Map<UiSound, String>? _files;
  bool _ready = false;
  Future<void>? _busy;

  @override
  bool get ready => _ready;

  @override
  Future<void> start(Map<UiSound, String> files) =>
      _serial(() => _start(files));

  @override
  Future<void> stop() => _serial(_stop);

  /// One start or stop at a time, in order.
  Future<void> _serial(Future<void> Function() run) {
    final previous = _busy ?? Future<void>.value();
    final next = previous.then((_) => run()).catchError((Object e) {
      debugPrint('UI sounds: $e');
      _ready = false;
    });
    _busy = next;
    return next;
  }

  Future<void> _start(Map<UiSound, String> files) async {
    final soloud = SoLoud.instance;
    if (!soloud.isInitialized) {
      await soloud.init(sampleRate: 48000, bufferSize: 512);
      _files = null;
    }
    if (mapEquals(files, _files)) {
      _ready = true;
      return;
    }
    _ready = false;
    for (final source in _sources.values) {
      await soloud.disposeSource(source);
    }
    _sources.clear();
    for (final MapEntry(key: sound, value: file) in files.entries) {
      try {
        _sources[sound] = file.startsWith('assets/')
            ? await soloud.loadAsset(file)
            : await soloud.loadFile(File(file).path);
      } catch (e) {
        debugPrint('UI sounds: cannot load ${sound.event} from $file: $e');
      }
    }
    _files = Map.of(files);
    _ready = true;
  }

  Future<void> _stop() async {
    _ready = false;
    _sources.clear();
    _files = null;
    final soloud = SoLoud.instance;
    if (soloud.isInitialized) soloud.deinit();
  }

  @override
  void play(UiSound sound, double volume) {
    final source = _sources[sound];
    if (!_ready || source == null) return;
    try {
      SoLoud.instance.play(source, volume: volume);
    } catch (e) {
      debugPrint('UI sounds: cannot play ${sound.event}: $e');
    }
  }
}
