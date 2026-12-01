import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import 'fonts.dart';
import 'theme.dart';

/// The user's preferences with the tokens and themes they produce, as the
/// app last loaded them (design 05 §5.7–5.10). Preferences are stored by
/// the core (`api::theme`); the tokens come from it too.
@immutable
class Appearance {
  Appearance({
    required this.prefs,
    required this.light,
    required this.dark,
    required this.performance,
  });

  final UiPreferences prefs;
  final ThemeTokens light;
  final ThemeTokens dark;
  final PerformanceStatus performance;

  late final ThemeData lightTheme = buildTheme(light);
  late final ThemeData darkTheme = buildTheme(dark);

  ThemeMode get themeMode => switch (prefs.themeMode) {
    ThemeModePref.light => ThemeMode.light,
    ThemeModePref.dark => ThemeMode.dark,
    ThemeModePref.system => ThemeMode.system,
  };

  /// The user's reduce-motion choice; null follows the OS.
  bool? get forcedReduceMotion => light.motion.reduceMotion;

  /// Loads everything at start-up (before the first frame), including the
  /// look's fonts.
  static Future<Appearance> load(RommBridge bridge) async {
    final prefs = await bridge.uiPreferences();
    final (light, dark, performance) = await (
      bridge.themeTokens(dark: false),
      bridge.themeTokens(dark: true),
      bridge.performanceStatus(),
    ).wait;
    await ThemeFonts.ensure(light);
    return Appearance(
      prefs: prefs,
      light: light,
      dark: dark,
      performance: performance,
    );
  }

  Appearance copyWith({
    UiPreferences? prefs,
    ThemeTokens? light,
    ThemeTokens? dark,
    PerformanceStatus? performance,
  }) => Appearance(
    prefs: prefs ?? this.prefs,
    light: light ?? this.light,
    dark: dark ?? this.dark,
    performance: performance ?? this.performance,
  );
}

/// FRB classes have no `copyWith`.
extension UiPreferencesCopy on UiPreferences {
  UiPreferences copyWith({
    String? theme,
    ThemeModePref? themeMode,
    String? Function()? accent,
    double? motionSpeed,
    ReduceMotionPref? reduceMotion,
    PerformanceModePref? performanceMode,
    ButtonHintsPref? Function()? buttonHints,
    bool? nintendoLayout,
    List<PageLayout>? pageLayouts,
    bool? sounds,
    double? soundVolume,
    String? Function()? language,
  }) {
    return UiPreferences(
      theme: theme ?? this.theme,
      themeMode: themeMode ?? this.themeMode,
      accent: accent == null ? this.accent : accent(),
      motionSpeed: motionSpeed ?? this.motionSpeed,
      reduceMotion: reduceMotion ?? this.reduceMotion,
      performanceMode: performanceMode ?? this.performanceMode,
      buttonHints: buttonHints == null ? this.buttonHints : buttonHints(),
      nintendoLayout: nintendoLayout ?? this.nintendoLayout,
      pageLayouts: pageLayouts ?? this.pageLayouts,
      sounds: sounds ?? this.sounds,
      soundVolume: soundVolume ?? this.soundVolume,
      language: language == null ? this.language : language(),
    );
  }
}

/// What `main` loaded. Overridden in `main` and in tests.
final initialAppearanceProvider = Provider<Appearance>(
  (ref) =>
      throw UnimplementedError('initialAppearanceProvider is not overridden'),
);

/// The live appearance. Changing a preference stores it in the core, then
/// reloads the tokens, so every widget redraws with the new values.
class AppearanceNotifier extends Notifier<Appearance> {
  @override
  Appearance build() => ref.read(initialAppearanceProvider);

  RommBridge get _bridge => ref.read(bridgeProvider);

  /// Stores `change(prefs)` and applies what the core stored.
  Future<void> update(UiPreferences Function(UiPreferences) change) async {
    final wanted = change(state.prefs);
    // Light/dark needs no new tokens: show it at once.
    state = state.copyWith(prefs: wanted);
    final stored = await _bridge.setUiPreferences(wanted);
    if (!ref.mounted) return;
    await _reload(stored);
  }

  /// Reloads tokens and performance status (after the monitor engaged).
  Future<void> refresh() => _reload(state.prefs);

  Future<void> _reload(UiPreferences prefs) async {
    final (light, dark, performance) = await (
      _bridge.themeTokens(dark: false),
      _bridge.themeTokens(dark: true),
      _bridge.performanceStatus(),
    ).wait;
    // A new look's fonts load before it shows.
    await ThemeFonts.ensure(light);
    if (!ref.mounted) return;
    state = Appearance(
      prefs: prefs,
      light: light,
      dark: dark,
      performance: performance,
    );
  }

  /// The frame monitor or benchmark reported a new status.
  Future<void> performanceChanged(PerformanceStatus status) async {
    final before = state.performance;
    state = state.copyWith(performance: status);
    if (before.effective != status.effective) await refresh();
  }

  Future<void> setThemeMode(ThemeModePref mode) =>
      update((p) => p.copyWith(themeMode: mode));

  /// A built-in theme whose accent to use; null restores the theme's own.
  Future<void> setAccent(String? themeId) =>
      update((p) => p.copyWith(accent: () => themeId));

  /// A built-in theme ("frost", "daybreak", …). An accent borrowed from
  /// the new theme is its own, so it is cleared.
  Future<void> setTheme(String id) => update(
    (p) =>
        p.copyWith(theme: id, accent: () => p.accent == id ? null : p.accent),
  );

  Future<void> setMotionSpeed(double speed) =>
      update((p) => p.copyWith(motionSpeed: speed));

  Future<void> setReduceMotion(ReduceMotionPref value) =>
      update((p) => p.copyWith(reduceMotion: value));

  Future<void> setPerformanceMode(PerformanceModePref mode) =>
      update((p) => p.copyWith(performanceMode: mode));

  Future<void> setButtonHints(ButtonHintsPref? hints) =>
      update((p) => p.copyWith(buttonHints: () => hints));

  Future<void> setNintendoLayout(bool on) =>
      update((p) => p.copyWith(nintendoLayout: on));

  /// UI sounds on or off (05 §5.5 Sound and music).
  Future<void> setSounds(bool on) => update((p) => p.copyWith(sounds: on));

  /// UI sound volume, 0–1.
  Future<void> setSoundVolume(double volume) =>
      update((p) => p.copyWith(soundVolume: volume));

  /// The interface language as a BCP 47 tag ("en"); null follows the OS
  /// (05 §5.10).
  Future<void> setLanguage(String? tag) =>
      update((p) => p.copyWith(language: () => tag));

  /// Remembers the layout chosen on a library page ("games/snes").
  Future<void> setPageLayout(String page, String layout) async {
    await _bridge.setPageLayout(page, layout);
    if (!ref.mounted) return;
    await _reload(await _bridge.uiPreferences());
  }
}

final appearanceProvider = NotifierProvider<AppearanceNotifier, Appearance>(
  AppearanceNotifier.new,
);
