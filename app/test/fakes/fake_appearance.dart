import 'dart:typed_data';

import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/theme/appearance.dart';

/// The appearance half of the fake core (`api::theme`): preferences kept in
/// memory and tokens shaped like the built-in themes (approximate values;
/// the real ones are Rust data). The frame monitor engages after
/// [engageAfterReports] reports while monitoring.
mixin FakeAppearance {
  /// Appearance calls, in order.
  final List<String> appearanceCalls = [];

  UiPreferences prefs = defaultPrefs();
  bool autoEngaged = false;
  bool benchmarkDone = true;
  BenchmarkVerdict benchmarkVerdict = BenchmarkVerdict.smooth;
  int engageAfterReports = 3;
  int _reports = 0;
  final List<FrameSample> frameReports = [];

  static UiPreferences defaultPrefs() => UiPreferences(
    theme: 'frost',
    themeMode: ThemeModePref.light,
    motionSpeed: 1,
    reduceMotion: ReduceMotionPref.system,
    performanceMode: PerformanceModePref.auto,
    nintendoLayout: false,
    pageLayouts: const [],
    sounds: false,
    soundVolume: 0.6,
  );

  static const _themes = ['frost', 'daybreak', 'sherbet'];

  bool get _effective => switch (prefs.performanceMode) {
    PerformanceModePref.on_ => true,
    PerformanceModePref.off => false,
    PerformanceModePref.auto => autoEngaged,
  };

  PerformanceStatus get performanceNow => PerformanceStatus(
    mode: prefs.performanceMode,
    autoEngaged: autoEngaged,
    effective: _effective,
    monitoring:
        prefs.performanceMode == PerformanceModePref.auto && !autoEngaged,
    benchmarkDone: benchmarkDone,
  );

  /// What `main` would load, synchronously.
  Appearance get appearanceNow => Appearance(
    prefs: prefs,
    light: tokensFor(dark: false),
    dark: tokensFor(dark: true),
    performance: performanceNow,
  );

  Future<UiPreferences> uiPreferences() async => prefs;

  Future<UiPreferences> setUiPreferences(UiPreferences p) async {
    appearanceCalls.add(
      'setUiPreferences ${p.theme} ${p.themeMode.name} ${p.accent} '
      '${p.motionSpeed} ${p.reduceMotion.name} ${p.performanceMode.name} '
      '${p.buttonHints?.name} ${p.nintendoLayout}',
    );
    if (p.performanceMode != prefs.performanceMode) autoEngaged = false;
    final theme = _themes.contains(p.theme) ? p.theme : 'frost';
    prefs = p.copyWith(
      theme: theme,
      motionSpeed: p.motionSpeed.clamp(0.5, 2.0),
      soundVolume: p.soundVolume.clamp(0.0, 1.0),
      accent: () => p.accent == theme ? null : p.accent,
    );
    return prefs;
  }

  Future<void> setPageLayout(String page, String? layout) async {
    appearanceCalls.add('setPageLayout $page $layout');
    final rest = prefs.pageLayouts.where((l) => l.page != page).toList();
    prefs = prefs.copyWith(
      pageLayouts: [
        ...rest,
        if (layout != null) PageLayout(page: page, layout: layout),
      ],
    );
  }

  Future<ThemeTokens> themeTokens({required bool dark}) async =>
      tokensFor(dark: dark);

  Future<PerformanceStatus> performanceStatus() async => performanceNow;

  Future<PerformanceStatus> reportFrameTimes(FrameSample sample) async {
    frameReports.add(sample);
    if (performanceNow.monitoring && ++_reports >= engageAfterReports) {
      autoEngaged = true;
    }
    return performanceNow;
  }

  Future<BenchmarkResult> recordBenchmark(FrameSample sample) async {
    appearanceCalls.add('recordBenchmark ${sample.frameCostsUs.length}');
    benchmarkDone = true;
    return BenchmarkResult(
      verdict: benchmarkVerdict,
      frames: sample.frameCostsUs.length,
      p90Ms: 30,
      budgetMs: 16.7,
    );
  }

  int frameWindowSize() => 120;

  /// Frame-time measurement: each batch as "page frames", and "end".
  final List<String> pageFrameCalls = [];

  LiveFrameTimes? recordPageFrames(PageFrames frames) {
    pageFrameCalls.add('${frames.page} ${frames.buildUs.length}');
    final worst = [
      for (var i = 0; i < frames.buildUs.length; i++)
        frames.buildUs[i] > frames.rasterUs[i]
            ? frames.buildUs[i]
            : frames.rasterUs[i],
    ].fold<int>(0, (a, b) => a > b ? a : b);
    final summary = FrameTimesSummary(
      frames: frames.buildUs.length,
      budgetUs: 16667,
      p50Us: worst,
      p90Us: worst,
      p99Us: worst,
      worstUs: worst,
      buildP99Us: frames.buildUs.isEmpty ? 0 : frames.buildUs.first,
      rasterP99Us: frames.rasterUs.isEmpty ? 0 : frames.rasterUs.first,
      overBudgetPercent: worst > 16667 ? 100 : 0,
      meetsTarget: worst <= 16667,
    );
    return LiveFrameTimes(
      page: frames.page,
      refreshHz: frames.refreshHz,
      now: summary,
      visit: summary,
    );
  }

  void endPageFrames() => pageFrameCalls.add('end');

  List<ThemeInfo> builtinThemes() => [
    for (final (id, name, accent) in [
      ('frost', 'Frost', 0xFF09827A),
      ('daybreak', 'Daybreak', 0xFFFFA35C),
      ('sherbet', 'Sherbet', 0xFF8FDF2A),
    ])
      ThemeInfo(
        id: id,
        name: name,
        description: '$name, a built-in look.',
        light: _swatch(accent, dark: false),
        dark: _swatch(accent, dark: true),
        displayFamily: 'Sora',
        displayBundled: true,
        tileShape: TileShapeToken.rounded,
        tileCorner: 0.1,
        panelRadius: 16,
      ),
  ];

  static ThemeSwatch _swatch(int accent, {required bool dark}) => ThemeSwatch(
    background: dark ? 0xFF0D141A : 0xFFECF2F5,
    surface: dark ? 0xFF151F27 : 0xFFFFFFFF,
    glassTint: dark ? 0x990F1820 : 0x9EF4F8FA,
    onSurface: dark ? 0xFFE8F1F5 : 0xFF0F1C2A,
    onSurfaceMuted: dark ? 0xFF93A5B2 : 0xFF526373,
    accent: Uint32List.fromList([accent, accent]),
    onAccent: 0xFFFFFFFF,
    focus: Uint32List.fromList([accent]),
    tileBackground: dark ? 0xFF17232C : 0xFFF8FBFC,
    tileBorder: dark ? 0xFF2A3A46 : 0xFFD3DEE5,
  );

  /// Tokens for the current preferences, shaped like the Rust resolution.
  ThemeTokens tokensFor({required bool dark}) {
    final performance = _effective;
    final speed = prefs.motionSpeed;
    int ms(int v) => (v / speed).round();
    SpringToken spring(double damping) =>
        SpringToken(damping: damping, frequency: 10 * speed);
    final sherbet = prefs.theme == 'sherbet';
    final daybreak = prefs.theme == 'daybreak';
    final accentTheme = prefs.accent ?? prefs.theme;
    final accent = switch (accentTheme) {
      'daybreak' => dark ? [0xFFFFB27A, 0xFFFF8CA6] : [0xFFFFA35C, 0xFFFF7896],
      'sherbet' => dark ? [0xFFA8F04C, 0xFFFFE45E] : [0xFF8FDF2A, 0xFFFFD83A],
      _ => dark ? [0xFF2CC9B6, 0xFF3A9FC4] : [0xFF09827A, 0xFF0F6A85],
    };
    final glassTint = dark ? 0x990F1820 : 0x9EF4F8FA;
    final surface = dark ? 0xFF151F27 : 0xFFFFFFFF;
    // Tests draw with the test font: no font files.
    FontToken font(String name) =>
        FontToken(requested: name, files: const [], variable: false);
    TypeStyleToken style(double size, int weight) =>
        TypeStyleToken(size: size, weight: weight, tracking: 0);
    return ThemeTokens(
      themeId: prefs.theme,
      themeName: prefs.theme,
      dark: dark,
      colors: ColorTokens(
        background: dark ? 0xFF0D141A : 0xFFECF2F5,
        wallpaper: Uint32List.fromList(
          dark ? [0xFF0F1F23, 0xFF111F28] : [0xFFE1ECEF, 0xFFD6E4EA],
        ),
        wallpaperGlows: Uint32List.fromList([0x3809827A, 0x290F6A85]),
        surface: surface,
        surfaceStrong: dark ? 0xEB0F1820 : 0xEBF4F8FA,
        surfaceVariant: dark ? 0xFF1E2B35 : 0xFFDFE8EE,
        onSurface: dark ? 0xFFE8F1F5 : 0xFF0F1C2A,
        onSurfaceMuted: dark ? 0xFF93A5B2 : 0xFF526373,
        onSurfaceFaint: dark ? 0xFF5D6B75 : 0xFF909CA7,
        accent: Uint32List.fromList(accent),
        onAccent: dark ? 0xFF03201D : 0xFFFFFFFF,
        focus: Uint32List.fromList(accent),
        focusGlow: 0x6622C9B4,
        favorite: 0xFFCC3A47,
        success: 0xFF1A8F59,
        warning: 0xFFA86F06,
        error: 0xFFCC3A47,
        info: accent.first,
        divider: dark ? 0xFF2A3A46 : 0xFFD3DEE5,
        shadow: dark ? 0x66000000 : 0x1F0F1C2A,
        scrim: dark ? 0xB80D141A : 0x660F1C2A,
        tileBackground: dark ? 0xFF17232C : 0xFFF8FBFC,
        tileBorder: dark ? 0xFF2A3A46 : 0xFFD3DEE5,
        onArt: 0xFFFFFFFF,
        artScrim: 0x59000000,
      ),
      focusWash: dark ? 0.55 : 0.42,
      surface: SurfaceTokens(
        material: performance ? SurfaceMaterial.solid : SurfaceMaterial.glass,
        blur: performance ? 0 : (sherbet ? 16 : 32),
        refraction: performance ? 0 : (sherbet ? 0.6 : 0.15),
        tintMix: 0.1,
        rimWidth: sherbet ? 1.5 : 1,
        sheen: 0.43,
        radius: daybreak ? 28 : (sherbet ? 24 : 16),
        pillRadius: sherbet || daybreak ? 999 : 12,
        glassOnTiles: false,
        fill: performance ? (surface & 0x00FFFFFF) | 0xF0000000 : glassTint,
        fillStrong: performance ? surface : (dark ? 0xEB0F1820 : 0xEBF4F8FA),
        rimColor: dark ? 0x24CFEFF7 : 0xB3FFFFFF,
        shadowBlur: 30,
        shadowOffset: 12,
      ),
      radii: const RadiusTokens(xs: 4, sm: 6.5, md: 9.5, lg: 12, xl: 16),
      focus: FocusTokens(
        style: FocusStyleToken.ring,
        width: sherbet ? 4 : 2.5,
        gap: 2.5,
        gradient: Uint32List.fromList(accent),
        glow: 0x6622C9B4,
        glowRadius: 14,
        scale: 1.08,
      ),
      typography: TypographyTokens(
        display: font(sherbet ? 'Unbounded' : (daybreak ? 'Fredoka' : 'Sora')),
        body: font('Atkinson Hyperlegible'),
        scale: 1,
        displayTight: sherbet ? 0.84 : 1,
        displayLarge: style(57, 600),
        displayMedium: style(45, 600),
        displaySmall: style(36, 600),
        headlineLarge: style(32, 600),
        headlineMedium: style(28, 600),
        headlineSmall: style(24, 600),
        titleLarge: style(22, 700),
        titleMedium: style(16, 700),
        titleSmall: style(14, 700),
        bodyLarge: style(16, 400),
        bodyMedium: style(14, 400),
        bodySmall: style(12, 400),
        labelLarge: style(14, 700),
        labelMedium: style(12, 700),
        labelSmall: style(11, 700),
      ),
      icons: const IconTokens(set_: 'tabler', style: 'outline', stroke: 1.5),
      motion: MotionTokens(
        fastMs: ms(120),
        mediumMs: ms(220),
        slowMs: ms(360),
        heroMs: ms(400),
        focus: spring(0.75),
        snappy: spring(0.75),
        gentle: spring(1),
        calm: SpringToken(damping: 1, frequency: 6.5 * speed),
        speed: speed,
        reduceMotion: switch (prefs.reduceMotion) {
          ReduceMotionPref.system => null,
          ReduceMotionPref.on_ => true,
          ReduceMotionPref.off => false,
        },
      ),
      layout: LayoutTokens(
        rowsHandheld: 3,
        rowsTablet: 4,
        rowsDesktop: 4,
        rowsTv: 4,
        tileShape: daybreak ? TileShapeToken.squircle : TileShapeToken.rounded,
        tileCorner: daybreak ? 0.4 : (sherbet ? 0.22 : 0.1),
        tileCornerFallback: daybreak ? 0.24 : (sherbet ? 0.22 : 0.1),
        tileBorderWidth: 1,
        folderColors: [
          FolderColor(
            key: 'fav',
            colors: Uint32List.fromList([0xFFF17A8A, 0xFFCF4A60]),
          ),
        ],
        hero: HeroStyleToken.background,
        pageLayouts: [
          const PageLayout(page: 'platforms', layout: 'grid'),
          const PageLayout(page: 'games', layout: 'grid'),
          ...prefs.pageLayouts,
        ],
        carouselFocusScale: 1.15,
        tabBarOnTop: false,
        hints: prefs.buttonHints ?? ButtonHintsPref.contextual,
      ),
      // RommDeck's own sound for every event, as in the core's defaults.
      sounds: [
        for (final event in const [
          'navigate',
          'select',
          'back',
          'tab',
          'folder_open',
          'folder_close',
          'launch',
          'error',
          'notification',
          'swap',
          'download_done',
          'sync_done',
          'conflict',
          'edit_pickup',
          'edit_place',
          'toggle',
        ])
          SoundToken(event: event, file: '$event.wav'),
      ],
      performanceMode: performance,
    );
  }
}
