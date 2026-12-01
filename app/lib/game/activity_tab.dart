import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';
import '../core/format.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'game_format.dart';
import 'game_providers.dart';

/// The Activity tab (design 05 §5.4): play time on this device and on every
/// device, the minutes played each week (the core buckets them, Monday-start
/// in the user's time zone), and this device's sessions.
class GameActivityTab extends ConsumerWidget {
  const GameActivityTab({super.key, required this.gameId});

  final int gameId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final activity = ref.watch(gameActivityProvider(gameId));
    return activity.when(
      skipLoadingOnRefresh: true,
      loading: () => const Padding(
        padding: EdgeInsets.all(RdSpace.xxl),
        child: PageLoading(),
      ),
      error: (e, _) => EmptyState(
        icon: RdIcons.error,
        title: context.l10n.activityErrorTitle,
        message: describeError(e),
        action: RdButton(
          id: 'activity:retry',
          label: context.l10n.commonTryAgain,
          icon: RdIcons.refresh,
          onPressed: () => ref.invalidate(gameActivityProvider(gameId)),
        ),
      ),
      data: (a) => _Activity(activity: a),
    );
  }
}

class _Activity extends StatelessWidget {
  const _Activity({required this.activity});

  final GameActivity activity;

  @override
  Widget build(BuildContext context) {
    final a = activity;
    final l = context.l10n;
    if (a.sessionCount == 0 && (a.minutesAllDevices ?? 0) == 0) {
      return EmptyState(
        icon: RdIcons.timerOff,
        title: l.activityEmptyTitle,
        message: l.activityEmptyMessage,
      );
    }
    final stats = <(String, String, IconData)>[
      (l.activityOnThisDevice, formatPlaytime(l, a.minutesHere), RdIcons.timer),
      (
        l.activityOnAllDevices,
        a.minutesAllDevices == null
            ? l.activityNotKnownYet
            : formatPlaytime(l, a.minutesAllDevices),
        RdIcons.devices,
      ),
      (l.activitySessionsHere, '${a.sessionCount}', RdIcons.gamepad),
      (
        l.activityLongestSession,
        formatPlaytime(l, a.longestMinutes),
        RdIcons.hourglass,
      ),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Wrap(
          spacing: RdSpace.md,
          runSpacing: RdSpace.md,
          children: [
            for (final (label, value, icon) in stats)
              _Stat(label: label, value: value, icon: icon),
          ],
        ),
        const SizedBox(height: RdSpace.xl),
        WeeklyPlayGraph(weeks: a.weeks),
        if (a.sessions.isNotEmpty) ...[
          const SizedBox(height: RdSpace.xl),
          SectionHeader(
            l.activitySessionsTitle,
            trailing: a.sessionCount > a.sessions.length
                ? l.activityLatestOf(a.sessions.length, a.sessionCount)
                : '${a.sessionCount}',
          ),
          for (final s in a.sessions) _SessionRow(session: s),
        ],
      ],
    );
  }
}

class _Stat extends StatelessWidget {
  const _Stat({required this.label, required this.value, required this.icon});

  final String label;
  final String value;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return MergeSemantics(
      child: Container(
        constraints: const BoxConstraints(minWidth: 170),
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                RdIconView(icon, size: 16, color: c.textMuted),
                const SizedBox(width: RdSpace.xs),
                Text(
                  label,
                  style: context.text.labelLarge?.copyWith(color: c.textMuted),
                ),
              ],
            ),
            const SizedBox(height: RdSpace.xs),
            Text(value, style: context.text.headlineSmall),
          ],
        ),
      ),
    );
  }
}

/// Minutes played per week as bars: one series in the theme's accent, on a
/// recessive baseline and grid. Each bar is focusable (left and right move
/// along the weeks) and a tap or hover picks one; the picked week's minutes
/// show above the plot, so no value relies on colour or on reading a bar's
/// height. Bars grow in on the `slow` duration, except with reduce motion.
class WeeklyPlayGraph extends StatefulWidget {
  const WeeklyPlayGraph({
    super.key,
    required this.weeks,
    this.plotHeight = 150,
  });

  final List<WeekPlaytime> weeks;
  final double plotHeight;

  @override
  State<WeeklyPlayGraph> createState() => _WeeklyPlayGraphState();
}

class _WeeklyPlayGraphState extends State<WeeklyPlayGraph> {
  late int _selected = widget.weeks.length - 1;

  @override
  void didUpdateWidget(WeeklyPlayGraph old) {
    super.didUpdateWidget(old);
    if (_selected >= widget.weeks.length) _selected = widget.weeks.length - 1;
  }

  void _pick(int i) {
    if (i != _selected) setState(() => _selected = i);
  }

  /// A round top for the axis: the next 30, 60 or 120 minutes above the
  /// longest week.
  static int _axisMax(int longest) {
    if (longest <= 0) return 60;
    final step = longest <= 120 ? 30 : (longest <= 600 ? 60 : 120);
    return ((longest + step - 1) ~/ step) * step;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final weeks = widget.weeks;
    if (weeks.isEmpty) return const SizedBox.shrink();
    final total = weeks.fold<int>(0, (s, w) => s + w.minutes);
    final longest = weeks.fold<int>(0, (m, w) => w.minutes > m ? w.minutes : m);
    final axisMax = _axisMax(longest);
    final sel = weeks[_selected.clamp(0, weeks.length - 1)];
    final isThisWeek = _selected == weeks.length - 1;
    final reduce = context.reduceMotion;
    final barColor = c.accentColor;
    final l = context.l10n;
    final selName = isThisWeek
        ? l.activityThisWeek
        : l.activityWeekOf(formatShortDate(l, sel.weekStart));
    final selValue = sel.minutes == 0
        ? l.activityNotPlayed
        : formatPlaytime(l, sel.minutes);
    return Semantics(
      container: true,
      label: l.activityGraphLabel(weeks.length, formatPlaytime(l, total)),
      child: Container(
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                Expanded(
                  child: Text(
                    l.activityLastWeeks(weeks.length),
                    style: context.text.titleMedium,
                  ),
                ),
                Text(
                  total == 0
                      ? l.activityNoPlay
                      : l.activityInAll(formatPlaytime(l, total)),
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
              ],
            ),
            const SizedBox(height: RdSpace.xs),
            Text(
              l.activityWeekValue(selName, selValue),
              key: const ValueKey('graph:selected'),
              style: context.text.bodyLarge?.copyWith(
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: RdSpace.md),
            SizedBox(
              height: widget.plotHeight + 22,
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  // The axis: its top and zero, recessive.
                  SizedBox(
                    width: 52,
                    child: Stack(
                      children: [
                        Positioned(
                          top: 0,
                          right: RdSpace.sm,
                          child: Text(
                            formatPlaytime(l, axisMax),
                            style: context.text.labelSmall?.copyWith(
                              color: c.textFaint,
                            ),
                          ),
                        ),
                        Positioned(
                          top: widget.plotHeight - 14,
                          right: RdSpace.sm,
                          child: Text(
                            '0',
                            style: context.text.labelSmall?.copyWith(
                              color: c.textFaint,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  Expanded(
                    child: Stack(
                      children: [
                        Positioned(
                          left: 0,
                          right: 0,
                          top: 0,
                          height: widget.plotHeight,
                          child: CustomPaint(
                            painter: _GridPainter(
                              line: c.divider,
                              baseline: c.textFaint,
                            ),
                          ),
                        ),
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            for (var i = 0; i < weeks.length; i++)
                              Expanded(
                                child: _Bar(
                                  index: i,
                                  week: weeks[i],
                                  last: i == weeks.length - 1,
                                  // Every third week, this week, and the
                                  // picked one carry their date.
                                  label:
                                      i == weeks.length - 1 ||
                                      i == _selected ||
                                      (weeks.length - 1 - i) % 3 == 0,
                                  fraction: weeks[i].minutes / axisMax,
                                  plotHeight: widget.plotHeight,
                                  color: barColor,
                                  selected: i == _selected,
                                  animate: !reduce,
                                  onPick: () => _pick(i),
                                ),
                              ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Bar extends StatelessWidget {
  const _Bar({
    required this.index,
    required this.week,
    required this.last,
    required this.label,
    required this.fraction,
    required this.plotHeight,
    required this.color,
    required this.selected,
    required this.animate,
    required this.onPick,
  });

  final int index;
  final WeekPlaytime week;
  final bool last;

  /// Draw its date under it (every third week, and this week).
  final bool label;
  final double fraction;
  final double plotHeight;
  final Color color;
  final bool selected;
  final bool animate;
  final VoidCallback onPick;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final height = (plotHeight * fraction.clamp(0.0, 1.0)).toDouble();
    final name = last
        ? l.activityThisWeek
        : l.activityWeekOf(formatShortDate(l, week.weekStart));
    final value = week.minutes == 0
        ? l.activityNotPlayed
        : formatPlaytime(l, week.minutes);
    Widget bar(double h) => Container(
      height: h,
      margin: const EdgeInsets.symmetric(horizontal: 3),
      decoration: BoxDecoration(
        color: selected ? color : color.withValues(alpha: 0.6),
        borderRadius: const BorderRadius.vertical(top: Radius.circular(4)),
      ),
    );
    return MouseRegion(
      onEnter: (_) => onPick(),
      child: NavFocusable(
        id: 'week:$index',
        group: 'weeks',
        label: l.activityWeekValue(name, value),
        selected: selected,
        confirmLabel: l.hintShow,
        onConfirm: onPick,
        onFocusChange: (f) {
          if (f) onPick();
        },
        focusScale: 1.04,
        radius: 6,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              height: plotHeight,
              child: Align(
                alignment: Alignment.bottomCenter,
                child: week.minutes == 0
                    ? const SizedBox(height: 0)
                    : animate
                    ? TweenAnimationBuilder<double>(
                        tween: Tween(begin: 0, end: height),
                        duration: context.motion.slow,
                        curve: context.motion.curve,
                        builder: (_, h, _) => bar(h.clamp(2, plotHeight)),
                      )
                    : bar(height.clamp(2, plotHeight)),
              ),
            ),
            const SizedBox(height: 6),
            SizedBox(
              height: 16,
              child: label
                  ? Text(
                      last ? l.activityNow : formatShortDate(l, week.weekStart),
                      textAlign: TextAlign.center,
                      maxLines: 1,
                      overflow: TextOverflow.visible,
                      softWrap: false,
                      style: context.text.labelSmall?.copyWith(
                        color: selected ? c.text : c.textFaint,
                      ),
                    )
                  : null,
            ),
          ],
        ),
      ),
    );
  }
}

/// The recessive grid: a baseline and a half line.
class _GridPainter extends CustomPainter {
  _GridPainter({required this.line, required this.baseline});

  final Color line;
  final Color baseline;

  @override
  void paint(Canvas canvas, Size size) {
    final grid = Paint()
      ..color = line
      ..strokeWidth = 1;
    canvas.drawLine(Offset(0, 0.5), Offset(size.width, 0.5), grid);
    canvas.drawLine(
      Offset(0, size.height / 2),
      Offset(size.width, size.height / 2),
      grid,
    );
    canvas.drawLine(
      Offset(0, size.height - 0.5),
      Offset(size.width, size.height - 0.5),
      Paint()
        ..color = baseline
        ..strokeWidth = 1,
    );
  }

  @override
  bool shouldRepaint(_GridPainter old) =>
      old.line != line || old.baseline != baseline;
}

class _SessionRow extends StatelessWidget {
  const _SessionRow({required this.session});

  final PlaySessionInfo session;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final s = session;
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.sm),
      child: NavFocusable(
        id: 'session:${s.id}',
        group: 'sessions',
        label: l.activitySessionLabel(
          formatPlaytime(l, s.minutes),
          formatDateTime(l, s.startedAt),
        ),
        semanticLabel: a11yList(l, [
          l.activitySessionLabel(
            formatPlaytime(l, s.minutes),
            formatDateTime(l, s.startedAt),
          ),
          s.player,
          s.uploaded ? l.savesOnRomm : l.activityNotSentYet,
        ]),
        focusScale: 1.02,
        radius: context.radii.md,
        child: Container(
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.lg,
            vertical: RdSpace.md,
          ),
          decoration: BoxDecoration(
            color: c.chip,
            borderRadius: BorderRadius.circular(context.radii.md),
          ),
          child: Row(
            children: [
              RdIconView(RdIcons.gamepad, size: 20, color: c.textMuted),
              const SizedBox(width: RdSpace.md),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      formatDateTime(l, s.startedAt),
                      style: context.text.titleSmall,
                    ),
                    Text(
                      s.player,
                      style: context.text.bodySmall?.copyWith(
                        color: c.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
              Text(
                formatPlaytime(l, s.minutes),
                style: context.text.titleSmall,
              ),
              const SizedBox(width: RdSpace.md),
              s.uploaded
                  ? InfoChip(l.savesOnRomm, icon: RdIcons.synced)
                  : InfoChip(
                      l.activityNotSentYet,
                      icon: RdIcons.hourglass,
                      color: c.warning,
                    ),
            ],
          ),
        ),
      ),
    );
  }
}
