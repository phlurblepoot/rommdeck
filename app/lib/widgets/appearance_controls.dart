import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:intl/intl.dart' show NumberFormat;
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/appearance.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'rd_icon_view.dart';

/// Light, dark or the OS's choice. Stored at once and applied live.
class ThemeModePicker extends ConsumerWidget {
  const ThemeModePicker({super.key, this.group});

  final String? group;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = context.l10n;
    return RdSegmented<ThemeModePref>(
      idPrefix: 'theme',
      group: group,
      options: [
        (ThemeModePref.light, l.optionLight, RdIcons.light),
        (ThemeModePref.dark, l.optionDark, RdIcons.dark),
        (ThemeModePref.system, l.optionSystem, RdIcons.autoMode),
      ],
      selected: ref.watch(appearanceProvider.select((a) => a.prefs.themeMode)),
      onChanged: ref.read(appearanceProvider.notifier).setThemeMode,
    );
  }
}

/// The interface language (05 §5.10): the device's, or one RommDeck has a
/// translation for (`AppLocalizations.supportedLocales`), each named in its
/// own language. Stored by the core (`UiPreferences.language`) and applied
/// at once.
class LanguagePicker extends ConsumerWidget {
  const LanguagePicker({super.key, this.group, this.idPrefix = 'language'});

  final String? group;
  final String idPrefix;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final stored = ref.watch(
      appearanceProvider.select((a) => a.prefs.language),
    );
    final chosen = supportedLocaleFor(stored);
    return RdSegmented<String?>(
      idPrefix: idPrefix,
      group: group,
      options: [
        (null, context.l10n.languageSystem, RdIcons.devices),
        for (final locale in AppLocalizations.supportedLocales)
          (localeTag(locale), languageName(locale), RdIcons.tag),
      ],
      selected: chosen == null ? null : localeTag(chosen),
      onChanged: ref.read(appearanceProvider.notifier).setLanguage,
    );
  }
}

/// Settings → Appearance (design 05 §5.7–5.10, 07 §7.3): the built-in
/// theme, light or dark, an accent from another theme, motion speed,
/// reduce motion, performance mode, button hints and the Nintendo layout.
/// Every change is stored by the core and applies at once.
class AppearanceSettings extends ConsumerWidget {
  const AppearanceSettings({super.key});

  static const speeds = [0.5, 0.75, 1.0, 1.5, 2.0];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final a = ref.watch(appearanceProvider);
    final notifier = ref.read(appearanceProvider.notifier);
    final themes = ref.watch(builtinThemesProvider);
    final p = a.prefs;
    final perf = a.performance;
    final current = themes.where((t) => t.id == p.theme).firstOrNull;
    final speed = speeds.reduce(
      (x, y) => (x - p.motionSpeed).abs() <= (y - p.motionSpeed).abs() ? x : y,
    );
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Row(
          title: l.settingsTheme,
          note: current?.description,
          child: const SizedBox.shrink(),
        ),
        ThemePicker(
          themes: themes,
          selected: p.theme,
          onPick: notifier.setTheme,
        ),
        const SizedBox(height: RdSpace.lg),
        _Row(title: l.settingsLightOrDark, child: const ThemeModePicker()),
        _Row(
          title: l.settingsAccent,
          note: l.settingsAccentNote,
          child: AccentPicker(
            themes: themes,
            theme: p.theme,
            selected: p.accent,
            onPick: notifier.setAccent,
          ),
        ),
        _Row(
          title: l.settingsMotionSpeed,
          child: RdSegmented<double>(
            idPrefix: 'speed',
            options: [
              for (final s in speeds)
                (s, l.settingsSpeedValue(_trim(l, s)), RdIcons.speed),
            ],
            selected: speed,
            onChanged: notifier.setMotionSpeed,
          ),
        ),
        _Row(
          title: l.settingsReduceMotion,
          note: l.settingsReduceMotionNote,
          child: RdSegmented<ReduceMotionPref>(
            idPrefix: 'reduce',
            options: [
              (ReduceMotionPref.system, l.optionSystem, RdIcons.devices),
              (ReduceMotionPref.on_, l.optionOn, RdIcons.accessibility),
              (ReduceMotionPref.off, l.optionOff, RdIcons.close),
            ],
            selected: p.reduceMotion,
            onChanged: notifier.setReduceMotion,
          ),
        ),
        _Row(
          title: l.settingsPerformanceMode,
          note: switch (perf.mode) {
            PerformanceModePref.auto when perf.effective =>
              l.settingsPerformanceEngaged,
            PerformanceModePref.auto => l.settingsPerformanceAuto,
            PerformanceModePref.on_ => l.settingsPerformanceOn,
            PerformanceModePref.off => l.settingsPerformanceOff,
          },
          child: RdSegmented<PerformanceModePref>(
            idPrefix: 'performance',
            options: [
              (PerformanceModePref.auto, l.optionAuto, RdIcons.sparkles),
              (PerformanceModePref.on_, l.optionOn, RdIcons.bolt),
              (PerformanceModePref.off, l.optionOff, RdIcons.layers),
            ],
            selected: p.performanceMode,
            onChanged: notifier.setPerformanceMode,
          ),
        ),
        _Row(
          title: l.settingsButtonHints,
          child: RdSegmented<ButtonHintsPref>(
            idPrefix: 'hints',
            options: [
              (ButtonHintsPref.always, l.optionAlways, RdIcons.gamepad),
              (ButtonHintsPref.contextual, l.optionContextual, RdIcons.tune),
              (ButtonHintsPref.off, l.optionOff, RdIcons.close),
            ],
            selected: a.light.layout.hints,
            onChanged: notifier.setButtonHints,
          ),
        ),
        _Row(
          title: l.settingsNintendoLayout,
          note: l.settingsNintendoLayoutNote,
          last: true,
          child: RdSegmented<bool>(
            idPrefix: 'nintendo',
            options: [
              (false, l.optionOff, RdIcons.close),
              (true, l.optionOn, RdIcons.check),
            ],
            selected: p.nintendoLayout,
            onChanged: notifier.setNintendoLayout,
          ),
        ),
      ],
    );
  }

  static String _trim(AppLocalizations l, double v) =>
      NumberFormat.decimalPattern(l.localeName).format(v);
}

/// The built-in themes as cards (design 07 §7.3): each shows its name, a
/// small preview in its own colours for the current mode, and its accent.
/// Choosing one applies it at once; the controller moves between cards.
class ThemePicker extends StatelessWidget {
  const ThemePicker({
    super.key,
    required this.themes,
    required this.selected,
    required this.onPick,
  });

  final List<ThemeInfo> themes;
  final String selected;
  final ValueChanged<String> onPick;

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: RdSpace.md,
      runSpacing: RdSpace.md,
      children: [
        for (final t in themes)
          _ThemeCard(
            info: t,
            selected: t.id == selected,
            onPick: () => onPick(t.id),
          ),
      ],
    );
  }
}

class _ThemeCard extends StatelessWidget {
  const _ThemeCard({
    required this.info,
    required this.selected,
    required this.onPick,
  });

  final ThemeInfo info;
  final bool selected;
  final VoidCallback onPick;

  static const width = 168.0;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final radius = context.radii.md;
    return NavFocusable(
      id: 'look:${info.id}',
      group: 'looks',
      label: context.l10n.settingsThemeLabel(info.name),
      selected: selected,
      confirmLabel: selected ? context.l10n.hintChosen : context.l10n.hintUse,
      onConfirm: onPick,
      radius: radius,
      child: Container(
        width: width,
        padding: const EdgeInsets.all(RdSpace.sm),
        decoration: BoxDecoration(
          color: c.chip,
          borderRadius: BorderRadius.circular(radius),
          border: Border.all(
            color: selected ? c.accentColor : c.divider,
            width: selected ? 2 : 1,
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            AspectRatio(
              aspectRatio: 16 / 10,
              child: ThemePreview(
                swatch: c.isDark ? info.dark : info.light,
                shape: info.tileShape,
                corner: info.tileCorner,
              ),
            ),
            const SizedBox(height: RdSpace.sm),
            Row(
              children: [
                Expanded(
                  child: Text(
                    info.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.titleSmall,
                  ),
                ),
                if (selected)
                  RdIconView(
                    RdIcons.checkCircle,
                    size: 18,
                    color: c.accentColor,
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// A theme in miniature: its background, a glass panel, two tiles in its
/// tile shape and an accent pill, in its colours for one mode.
class ThemePreview extends StatelessWidget {
  const ThemePreview({
    super.key,
    required this.swatch,
    required this.shape,
    required this.corner,
  });

  final ThemeSwatch swatch;
  final TileShapeToken shape;
  final double corner;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      painter: _PreviewPainter(swatch, shape, corner, context.radii.sm),
    );
  }
}

class _PreviewPainter extends CustomPainter {
  const _PreviewPainter(this.s, this.shape, this.corner, this.radius);

  final ThemeSwatch s;
  final TileShapeToken shape;
  final double corner;
  final double radius;

  @override
  void paint(Canvas canvas, Size size) {
    final r = Radius.circular(radius);
    final all = Offset.zero & size;
    canvas.drawRRect(
      RRect.fromRectAndRadius(all, r),
      Paint()..color = Color(s.background),
    );
    final pad = size.shortestSide * 0.1;
    final panel = all.deflate(pad);
    canvas.drawRRect(
      RRect.fromRectAndRadius(panel, r),
      Paint()..color = Color(s.glassTint),
    );
    // Two tiles in the look's shape.
    final side = panel.height * 0.55;
    for (var i = 0; i < 2; i++) {
      final tile = Rect.fromLTWH(
        panel.left + pad + i * (side + pad * 0.6),
        panel.top + pad,
        side,
        side,
      );
      final tr = Radius.circular(side * corner);
      final fill = Paint()..color = Color(s.tileBackground);
      final edge = Paint()
        ..style = PaintingStyle.stroke
        ..color = Color(s.tileBorder);
      if (shape == TileShapeToken.squircle) {
        final rs = RSuperellipse.fromRectAndRadius(tile, tr);
        canvas.drawRSuperellipse(rs, fill);
        canvas.drawRSuperellipse(rs, edge);
      } else {
        final rr = RRect.fromRectAndRadius(tile, tr);
        canvas.drawRRect(rr, fill);
        canvas.drawRRect(rr, edge);
      }
    }
    // Text lines and the accent pill.
    final x = panel.left + pad + 2 * (side + pad * 0.6);
    final lineH = panel.height * 0.09;
    for (var i = 0; i < 2; i++) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(
            x,
            panel.top + pad + i * lineH * 2,
            (panel.right - pad - x) * (i == 0 ? 1 : 0.6),
            lineH,
          ),
          Radius.circular(lineH / 2),
        ),
        Paint()..color = Color(i == 0 ? s.onSurface : s.onSurfaceMuted),
      );
    }
    final pill = Rect.fromLTWH(
      panel.left + pad,
      panel.bottom - pad - panel.height * 0.18,
      panel.width * 0.5,
      panel.height * 0.18,
    );
    canvas.drawRRect(
      RRect.fromRectAndRadius(pill, Radius.circular(pill.height / 2)),
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            for (final v in s.accent) Color(v),
            if (s.accent.length == 1) Color(s.accent.first),
          ],
        ).createShader(pill),
    );
  }

  @override
  bool shouldRepaint(_PreviewPainter old) =>
      old.s != s ||
      old.shape != shape ||
      old.corner != corner ||
      old.radius != radius;
}

/// Accent choices: the theme's own, or another built-in theme's accent,
/// as round swatches in their colours for the current mode.
class AccentPicker extends StatelessWidget {
  const AccentPicker({
    super.key,
    required this.themes,
    required this.theme,
    required this.selected,
    required this.onPick,
  });

  final List<ThemeInfo> themes;

  /// The current theme, whose own accent is the first choice.
  final String theme;
  final String? selected;
  final ValueChanged<String?> onPick;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    Widget swatch(String id, String label, List<int> colors, bool chosen) {
      final size = 36.0;
      return NavFocusable(
        id: 'accent:$id',
        group: 'accents',
        label: context.l10n.settingsAccentLabel(label),
        selected: chosen,
        confirmLabel: context.l10n.hintUse,
        onConfirm: () => onPick(id == theme ? null : id),
        radius: size / 2,
        child: Container(
          width: size,
          height: size,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                for (final v in colors) Color(v),
                if (colors.length == 1) Color(colors.first),
              ],
            ),
            border: Border.all(
              color: chosen ? c.text : c.divider,
              width: chosen ? 2.5 : 1,
            ),
          ),
        ),
      );
    }

    return Wrap(
      spacing: RdSpace.sm,
      runSpacing: RdSpace.sm,
      children: [
        for (final t in themes)
          swatch(
            t.id,
            t.id == theme ? context.l10n.settingsAccentOwn : t.name,
            c.isDark ? t.dark.accent : t.light.accent,
            t.id == (selected ?? theme),
          ),
      ],
    );
  }
}

/// RommDeck's built-in themes (sync bridge call).
final builtinThemesProvider = Provider<List<ThemeInfo>>(
  (ref) => ref.watch(bridgeProvider).builtinThemes(),
);

class _Row extends StatelessWidget {
  const _Row({
    required this.title,
    required this.child,
    this.note,
    this.last = false,
  });

  final String title;
  final String? note;
  final Widget child;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: EdgeInsets.only(bottom: last ? 0 : RdSpace.lg),
      child: Wrap(
        spacing: RdSpace.lg,
        runSpacing: RdSpace.sm,
        crossAxisAlignment: WrapCrossAlignment.center,
        alignment: WrapAlignment.spaceBetween,
        children: [
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 200, maxWidth: 360),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(title, style: context.text.titleMedium),
                if (note != null)
                  Text(
                    note!,
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                  ),
              ],
            ),
          ),
          FittedBox(fit: BoxFit.scaleDown, child: child),
        ],
      ),
    );
  }
}
