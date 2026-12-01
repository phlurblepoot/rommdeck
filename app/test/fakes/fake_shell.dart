import 'package:rommdeck/core/bridge.dart';

/// The shell half of the fake core (`api::shell`): battery and network,
/// the controller in use, the glyph table and hint rule (the same as
/// `rd_input::glyphs`, kept short), and a Sync center in memory.
mixin FakeShell {
  /// Shell calls, in order.
  final List<String> shellCalls = [];

  DeviceStatus device = const DeviceStatus(
    battery: BatteryInfo(percent: 76, charging: false),
    network: NetworkKind.wifi,
  );

  ControllerStatus controller = const ControllerStatus(
    connected: false,
    family: ControllerFamily.xbox,
  );

  List<SyncWaitingItem> syncWaiting = [
    const SyncWaitingItem(
      gameId: 106,
      gameName: 'Sky Garden',
      reason: SyncWaitReason.upload,
      since: '2026-11-30T19:42:00Z',
    ),
  ];
  List<ConflictInfo> syncConflicts = [];
  List<SyncRecentItem> syncRecent = const [
    SyncRecentItem(
      gameId: 100,
      gameName: 'Lantern Keep',
      at: '2026-11-30T18:20:00Z',
    ),
  ];
  bool syncing = false;

  SyncState get syncStateNow => syncConflicts.isNotEmpty
      ? SyncState.conflict
      : syncing
      ? SyncState.syncing
      : syncWaiting.isNotEmpty
      ? SyncState.waiting
      : SyncState.synced;

  Future<DeviceStatus> deviceStatus() async => device;

  ControllerStatus controllerStatus() => controller;

  static const _letters = {
    ControllerFamily.xbox: ['A', 'B', 'X', 'Y'],
    ControllerFamily.nintendo: ['B', 'A', 'Y', 'X'],
  };
  static const _ps = [
    (GlyphShape.cross, 'Cross'),
    (GlyphShape.circle, 'Circle'),
    (GlyphShape.square, 'Square'),
    (GlyphShape.triangle, 'Triangle'),
  ];
  static const _positions = ['Bottom', 'Right', 'Left', 'Top'];

  /// Bottom, right, left, top: the face button doing [a] with [nintendo].
  static int? _face(NavAction a, bool nintendo) => switch (a) {
    NavAction.confirm => nintendo ? 1 : 0,
    NavAction.back => nintendo ? 0 : 1,
    NavAction.options => nintendo ? 3 : 2,
    NavAction.search => nintendo ? 2 : 3,
    _ => null,
  };

  static (GlyphShape, String) _other(NavAction a, ControllerFamily f) {
    final xbox = f == ControllerFamily.xbox;
    final nin = f == ControllerFamily.nintendo;
    return switch (a) {
      NavAction.tabPrev => (
        GlyphShape.bumper,
        xbox ? 'LB' : (nin ? 'L' : 'L1'),
      ),
      NavAction.tabNext => (
        GlyphShape.bumper,
        xbox ? 'RB' : (nin ? 'R' : 'R1'),
      ),
      NavAction.panelLeft => (
        GlyphShape.trigger,
        xbox ? 'LT' : (nin ? 'ZL' : 'L2'),
      ),
      NavAction.panelRight => (
        GlyphShape.trigger,
        xbox ? 'RT' : (nin ? 'ZR' : 'R2'),
      ),
      NavAction.start => switch (f) {
        ControllerFamily.xbox => (GlyphShape.menu, 'Menu'),
        ControllerFamily.playStation => (GlyphShape.pill, 'Options'),
        ControllerFamily.nintendo => (GlyphShape.plus, '+'),
        ControllerFamily.generic => (GlyphShape.pill, 'Start'),
      },
      NavAction.select || NavAction.swapScreens => switch (f) {
        ControllerFamily.xbox => (GlyphShape.view, 'View'),
        ControllerFamily.playStation => (GlyphShape.pill, 'Share'),
        ControllerFamily.nintendo => (GlyphShape.minus, '−'),
        ControllerFamily.generic => (GlyphShape.pill, 'Select'),
      },
      NavAction.letterPrev => (GlyphShape.stick, xbox || nin ? 'LS' : 'L3'),
      NavAction.letterNext => (GlyphShape.stick, xbox || nin ? 'RS' : 'R3'),
      _ => (GlyphShape.dpad, 'D-pad'),
    };
  }

  List<ButtonGlyph> buttonGlyphs(
    ControllerFamily family, {
    required bool nintendoLayout,
  }) {
    shellCalls.add('buttonGlyphs ${family.name} $nintendoLayout');
    return [
      for (final a in NavAction.values)
        if (_face(a, nintendoLayout) case final i?)
          switch (family) {
            ControllerFamily.playStation => ButtonGlyph(
              action: a,
              shape: _ps[i].$1,
              text: _ps[i].$2,
              position: FacePosition.values[i],
            ),
            ControllerFamily.generic => ButtonGlyph(
              action: a,
              shape: GlyphShape.position,
              text: _positions[i],
              position: FacePosition.values[i],
            ),
            _ => ButtonGlyph(
              action: a,
              shape: GlyphShape.letter,
              text: _letters[family]![i],
              position: FacePosition.values[i],
            ),
          }
        else
          ButtonGlyph(
            action: a,
            shape: _other(a, family).$1,
            text: _other(a, family).$2,
          ),
    ];
  }

  static const _obvious = {
    NavAction.confirm,
    NavAction.back,
    NavAction.up,
    NavAction.down,
    NavAction.left,
    NavAction.right,
    NavAction.tabPrev,
    NavAction.tabNext,
  };

  List<NavAction> visibleHints(ButtonHintsPref mode, List<NavAction> offered) =>
      switch (mode) {
        ButtonHintsPref.off => const [],
        ButtonHintsPref.always => offered,
        ButtonHintsPref.contextual =>
          offered.where((a) => !_obvious.contains(a)).toList(),
      };

  SyncOverview get syncOverviewNow => SyncOverview(
    state: syncStateNow,
    online: true,
    syncing: syncing,
    waiting: syncWaiting,
    conflicts: syncConflicts,
    recent: syncRecent,
    lastSync: '2026-11-30T18:20:00Z',
    canSyncNow: !syncing,
  );

  Future<SyncOverview> syncOverview() async => syncOverviewNow;

  Future<SyncOverview> syncNow() async {
    shellCalls.add('syncNow');
    syncWaiting = [];
    return syncOverviewNow;
  }

  Future<void> resolveSyncConflict(
    int conflictId,
    ConflictChoiceDto choice,
  ) async {
    shellCalls.add('resolveSyncConflict $conflictId ${choice.name}');
    syncConflicts = syncConflicts.where((c) => c.id != conflictId).toList();
  }
}
