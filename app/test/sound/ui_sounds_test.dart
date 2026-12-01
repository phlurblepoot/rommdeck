import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/sound/sound_gate.dart';
import 'package:rommdeck/sound/sound_player.dart';
import 'package:rommdeck/sound/ui_sounds.dart';

/// Records what the sound service asks of the audio output.
class FakeSoundPlayer implements SoundPlayer {
  final List<String> log = [];
  final List<(UiSound, double)> played = [];
  Map<UiSound, String>? files;
  bool _ready = false;

  /// No audio device: starting fails.
  bool broken = false;

  @override
  bool get ready => _ready;

  @override
  Future<void> start(Map<UiSound, String> files) async {
    log.add('start ${files.length}');
    this.files = files;
    _ready = !broken;
  }

  @override
  void play(UiSound sound, double volume) => played.add((sound, volume));

  @override
  Future<void> stop() async {
    log.add('stop');
    _ready = false;
  }
}

/// A clock the test moves by hand.
class TestClock {
  DateTime now = DateTime(2026, 12, 1, 12);

  void advance(int ms) => now = now.add(Duration(milliseconds: ms));
}

Map<UiSound, String> get allFiles => {
  for (final s in UiSound.values) s: 'assets/sounds/${s.event}.wav',
};

void main() {
  group('SoundGate', () {
    test('thins fast navigation and lets specific sounds win', () {
      final clock = TestClock();
      final gate = SoundGate(clock: () => clock.now);
      // (ms since the previous request, sound, generic, plays)
      final table = <(int, UiSound, bool, bool)>[
        (0, UiSound.navigate, false, true),
        // A held d-pad repeats every 60 ms: about every other step clicks.
        (60, UiSound.navigate, false, false),
        (60, UiSound.navigate, false, true),
        (60, UiSound.navigate, false, false),
        (60, UiSound.navigate, false, true),
        // A folder opened, then navigation's own confirm: one sound.
        (500, UiSound.folderOpen, false, true),
        (5, UiSound.select, true, false),
        // A plain confirm on its own sounds.
        (500, UiSound.select, true, true),
        // The same change reported twice plays once.
        (500, UiSound.downloadDone, false, true),
        (10, UiSound.downloadDone, false, false),
        // A specific sound right after another still plays.
        (10, UiSound.toggle, false, true),
        (100, UiSound.back, true, true),
      ];
      for (final (i, (ms, sound, generic, plays)) in table.indexed) {
        clock.advance(ms);
        expect(
          gate.allow(sound, generic: generic),
          plays,
          reason: 'step $i: $sound',
        );
      }
    });
  });

  group('UiSounds', () {
    late FakeSoundPlayer player;
    late TestClock clock;
    late UiSounds sounds;

    setUp(() {
      player = FakeSoundPlayer();
      clock = TestClock();
      sounds = UiSounds(player, gate: SoundGate(clock: () => clock.now));
    });
    tearDown(() => sounds.dispose());

    Future<void> flush() => Future<void>.delayed(Duration.zero);

    test('is quiet until sounds are turned on', () async {
      sounds.configure(enabled: false, volume: 0.6, files: allFiles);
      sounds.play(UiSound.select);
      await flush();
      expect(player.log, isEmpty, reason: 'no audio output on a first run');
      expect(player.played, isEmpty);

      sounds.configure(enabled: true, volume: 0.6, files: allFiles);
      await flush();
      expect(player.log, ['start 16'], reason: 'turning on preloads');
      sounds.play(UiSound.select);
      expect(player.played, [(UiSound.select, 0.6)]);

      // The volume follows the setting; turning off closes the output.
      sounds.configure(enabled: true, volume: 0.25, files: allFiles);
      clock.advance(200);
      sounds.play(UiSound.back);
      expect(player.played.last, (UiSound.back, 0.25));
      sounds.configure(enabled: false, volume: 0.25, files: allFiles);
      await flush();
      expect(player.log.last, 'stop');
      clock.advance(200);
      sounds.play(UiSound.select);
      expect(player.played, hasLength(2));
    });

    test('a theme without a file for an event is silent for it', () async {
      sounds.configure(
        enabled: true,
        volume: 1,
        files: {UiSound.select: 'assets/sounds/select.wav'},
      );
      await flush();
      sounds.play(UiSound.navigate);
      sounds.play(UiSound.select);
      expect(player.played.map((p) => p.$1), [UiSound.select]);
    });

    test('a running game owns the speakers', () async {
      sounds.configure(enabled: true, volume: 1, files: allFiles);
      await flush();
      sounds.gameRunning(true);
      expect(player.played.map((p) => p.$1), [UiSound.launch]);
      clock.advance(500);
      sounds.play(UiSound.notification);
      expect(player.played, hasLength(1), reason: 'silent while it runs');
      sounds.gameRunning(false);
      clock.advance(500);
      sounds.play(UiSound.notification);
      expect(player.played.last.$1, UiSound.notification);
    });

    test('tabs and folders sound from the page stack', () async {
      sounds.configure(enabled: true, volume: 1, files: allFiles);
      await flush();
      final home = ShellState.initial();
      final library = ShellState(tab: ShellTab.library, stacks: home.stacks);
      final folder = ShellState(
        tab: ShellTab.library,
        stacks: {
          ...home.stacks,
          ShellTab.library: [
            const PlatformsRoute(),
            const GamesRoute(title: 'SNES', platformId: 2),
          ],
        },
      );
      final game = ShellState(
        tab: ShellTab.library,
        stacks: {
          ...folder.stacks,
          ShellTab.library: [
            ...folder.stacks[ShellTab.library]!,
            const GameRoute(1, title: 'A game'),
          ],
        },
      );
      // (before, after, sound)
      final table = <(ShellState, ShellState, UiSound?)>[
        (home, library, UiSound.tab),
        (library, folder, UiSound.folderOpen),
        (folder, game, null),
        (game, folder, null),
        (folder, library, UiSound.folderClose),
        (library, home, UiSound.tab),
      ];
      for (final (before, after, sound) in table) {
        clock.advance(500);
        final n = player.played.length;
        sounds.shellChanged(before, after);
        expect(
          player.played.skip(n).map((p) => p.$1).firstOrNull,
          sound,
          reason: '${before.current.scopeId} -> ${after.current.scopeId}',
        );
      }
    });

    test('core events and a finished sync sound', () async {
      sounds.configure(enabled: true, volume: 1, files: allFiles);
      await flush();
      // (event, sound)
      final table = <(AppEvent, UiSound?)>[
        (
          const AppEvent.notice(
            level: NoticeLevel.error,
            notice: Notice.signInRefused(),
          ),
          UiSound.error,
        ),
        (
          const AppEvent.notice(
            level: NoticeLevel.success,
            notice: Notice.saveUploaded(),
          ),
          UiSound.notification,
        ),
        (
          const AppEvent.downloadFinished(gameId: 1, gameName: 'A'),
          UiSound.downloadDone,
        ),
        (const AppEvent.installChanged(gameId: 1), null),
      ];
      for (final (event, sound) in table) {
        clock.advance(500);
        final n = player.played.length;
        sounds.event(event);
        expect(
          player.played.skip(n).map((p) => p.$1).firstOrNull,
          sound,
          reason: '$event',
        );
      }
      clock.advance(500);
      sounds.syncChanged(SyncState.syncing, SyncState.waiting);
      sounds.syncChanged(SyncState.synced, SyncState.synced);
      expect(player.played.last.$1, isNot(UiSound.syncDone));
      sounds.syncChanged(SyncState.syncing, SyncState.synced);
      expect(player.played.last.$1, UiSound.syncDone);
    });

    test('without an audio device it does not retry on every sound', () async {
      player.broken = true;
      sounds.configure(enabled: true, volume: 1, files: allFiles);
      await flush();
      expect(player.log, ['start 16']);
      for (var i = 0; i < 5; i++) {
        clock.advance(200);
        sounds.play(UiSound.select);
        await flush();
      }
      expect(player.log, ['start 16'], reason: 'it waits before trying again');
      expect(player.played, isEmpty);
      // Turning sounds off and on again tries at once.
      sounds.configure(enabled: false, volume: 1, files: allFiles);
      player.broken = false;
      sounds.configure(enabled: true, volume: 1, files: allFiles);
      await flush();
      expect(player.log.last, 'start 16');
      clock.advance(200);
      sounds.play(UiSound.select);
      expect(player.played, [(UiSound.select, 1.0)]);
    });

    test('theme sound files map to assets or a pack folder', () {
      final files = soundFiles(const [
        SoundToken(event: 'navigate', file: 'navigate.wav'),
        SoundToken(event: 'select'),
        SoundToken(event: 'back', file: ''),
        SoundToken(event: 'tab', file: '/packs/glass/tab.ogg'),
        SoundToken(event: 'not_an_event', file: 'x.wav'),
      ]);
      expect(files, {
        UiSound.navigate: 'assets/sounds/navigate.wav',
        UiSound.tab: '/packs/glass/tab.ogg',
      });
    });
  });
}
