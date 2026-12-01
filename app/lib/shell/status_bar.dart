import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/game_tile.dart' show ProgressRing;
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';
import 'glyphs.dart';
import 'shell_panels.dart';
import 'shell_state.dart';

/// The status bar (design 05 §5.1). Left: LT, the avatar, the sync
/// indicator and the download indicator. Centre: the focused item's name.
/// Right: notifications, network, battery, the clock and RT. Battery and
/// network the OS does not report are hidden. Every part can be tapped:
/// the indicators open the Activity panel, the right-hand pill Quick
/// Settings, the bell the notification centre and the avatar the menu.
class StatusBar extends ConsumerWidget {
  const StatusBar({super.key, this.fallbackTitle});

  final String? fallbackTitle;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final width = MediaQuery.sizeOf(context).width;
    final compact = width < 900;
    final pillWidth = compact ? width * 0.36 : 520.0;
    final side = ((width - RdSpace.xl * 2 - pillWidth) / 2 - RdSpace.sm).clamp(
      0.0,
      double.infinity,
    );
    final hints = context.tokens.layout.hints != ButtonHintsPref.off;
    // The bar keeps its height: its text grows to 1.5× at most, and every
    // part says all of it to screen readers (05 §5.10).
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: kChromeTextScale,
      child: SizedBox(
        height: 60,
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.xl,
            vertical: RdSpace.sm,
          ),
          child: Stack(
            alignment: Alignment.center,
            children: [
              Align(
                alignment: Alignment.centerLeft,
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: side),
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    alignment: Alignment.centerLeft,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (hints) ...[
                          const _Trigger(NavCommand.panelLeft),
                          const SizedBox(width: RdSpace.sm),
                        ],
                        const _Avatar(),
                        const SizedBox(width: RdSpace.sm),
                        const SyncIndicator(),
                        const _DownloadIndicator(),
                      ],
                    ),
                  ),
                ),
              ),
              ConstrainedBox(
                constraints: BoxConstraints(maxWidth: pillWidth),
                child: _TitlePill(fallback: fallbackTitle),
              ),
              Align(
                alignment: Alignment.centerRight,
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: side),
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    alignment: Alignment.centerRight,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        const _Bell(),
                        const SizedBox(width: RdSpace.sm),
                        const _DevicePill(),
                        if (hints) ...[
                          const SizedBox(width: RdSpace.sm),
                          const _Trigger(NavCommand.panelRight),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

void _send(BuildContext context, NavCommand command) =>
    NavRoot.of(context).handle(command);

/// Something in the status bar that can be tapped or clicked.
class _Tap extends StatelessWidget {
  const _Tap({required this.label, required this.onTap, required this.child});

  final String label;
  final VoidCallback onTap;
  final Widget child;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    button: true,
    label: label,
    excludeSemantics: true,
    onTap: onTap,
    child: MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: child,
      ),
    ),
  );
}

/// LT or RT at the bar's ends: the panel button's glyph.
class _Trigger extends StatelessWidget {
  const _Trigger(this.command);

  final NavCommand command;

  @override
  Widget build(BuildContext context) => _Tap(
    label: command == NavCommand.panelLeft
        ? context.l10n.activityTitle
        : context.l10n.quickSettingsTitle,
    onTap: () => _send(context, command),
    child: CommandGlyph(command, size: 24),
  );
}

class _Avatar extends ConsumerWidget {
  const _Avatar();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final name = ref.watch(statusProvider.select((s) => s.username)) ?? '?';
    return _Tap(
      label: context.l10n.statusMenu,
      onTap: () => _send(context, NavCommand.start),
      child: Container(
        width: 40,
        height: 40,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          gradient: context.rd.accent,
          border: Border.all(color: context.rd.glassRim, width: 2),
        ),
        alignment: Alignment.center,
        child: Text(
          name.isEmpty ? '?' : name.characters.first.toUpperCase(),
          style: context.text.titleMedium?.copyWith(color: context.rd.onAccent),
        ),
      ),
    );
  }
}

/// The sync indicator's icon, colour and words for a state.
(IconData, Color, String) syncLook(BuildContext context, SyncState state) {
  final c = context.rd;
  final l = context.l10n;
  return switch (state) {
    SyncState.synced => (RdIcons.synced, c.success, l.syncStateSynced),
    SyncState.syncing => (RdIcons.sync, c.accentColor, l.syncStateSyncing),
    SyncState.waiting => (RdIcons.upload, c.warning, l.syncStateWaiting),
    SyncState.offline => (RdIcons.cloudOff, c.textMuted, l.syncStateOffline),
    SyncState.conflict => (RdIcons.syncProblem, c.danger, l.syncStateConflict),
  };
}

/// Synced, syncing (turning), waiting to upload (with how many games),
/// offline, or conflict (with how many). The core decides (`AppStatus.sync`).
class SyncIndicator extends ConsumerStatefulWidget {
  const SyncIndicator({super.key});

  @override
  ConsumerState<SyncIndicator> createState() => _SyncIndicatorState();
}

class _SyncIndicatorState extends ConsumerState<SyncIndicator>
    with SingleTickerProviderStateMixin {
  late final AnimationController _spin = AnimationController(vsync: this);

  @override
  void dispose() {
    _spin.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final status = ref.watch(statusProvider);
    final state = status.sync_;
    final (icon, color, label) = syncLook(context, state);
    final count = switch (state) {
      SyncState.waiting => status.syncWaiting,
      SyncState.conflict => status.syncConflicts,
      _ => 0,
    };
    final spinning = state == SyncState.syncing && !context.reduceMotion;
    if (spinning && !_spin.isAnimating) {
      _spin.duration = context.motion.slow * 4;
      _spin.repeat();
    } else if (!spinning && _spin.isAnimating) {
      _spin.stop();
      _spin.value = 0;
    }
    return Padding(
      padding: const EdgeInsets.only(right: RdSpace.sm),
      child: _Tap(
        label: count > 0
            ? context.l10n.statusSyncCount(label, count)
            : context.l10n.statusSync(label),
        onTap: () => _send(context, NavCommand.panelLeft),
        child: GlassPill(
          tint: state == SyncState.synced ? null : color,
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.md - 2,
            vertical: RdSpace.sm - 2,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              RotationTransition(
                turns: _spin,
                child: RdIconView(icon, size: 20, color: color),
              ),
              if (count > 0) ...[
                const SizedBox(width: RdSpace.xs + 2),
                Text(
                  '$count',
                  style: context.text.labelLarge?.copyWith(color: color),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _DownloadIndicator extends ConsumerWidget {
  const _DownloadIndicator();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final queue = ref.watch(downloadsProvider).value ?? const [];
    final live = ref.watch(downloadProgressProvider);
    if (queue.isEmpty) return const SizedBox.shrink();
    var received = BigInt.zero;
    var total = BigInt.zero;
    for (final d in queue) {
      final p = live[d.game.id];
      received += p?.received ?? d.received;
      total += p?.total ?? d.total;
    }
    final fraction = total > BigInt.zero ? received / total : 0.0;
    return _Tap(
      label: context.l10n.statusDownloading(
        queue.length,
        (fraction * 100).round(),
      ),
      onTap: () => _send(context, NavCommand.panelLeft),
      child: GlassPill(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.md - 2,
          vertical: RdSpace.sm - 2,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            SizedBox(
              width: 18,
              height: 18,
              child: ProgressRing(value: fraction, stroke: 2.5),
            ),
            const SizedBox(width: RdSpace.xs + 2),
            Text('${queue.length}', style: context.text.labelLarge),
          ],
        ),
      ),
    );
  }
}

class _TitlePill extends StatefulWidget {
  const _TitlePill({this.fallback});

  final String? fallback;

  @override
  State<_TitlePill> createState() => _TitlePillState();
}

class _TitlePillState extends State<_TitlePill> {
  // Each change gets its own key: going A, B, A within one crossfade would
  // otherwise give the switcher two children keyed A.
  String? _title;
  int _change = 0;

  @override
  Widget build(BuildContext context) {
    final nav = NavRoot.of(context);
    return ValueListenableBuilder<NavFocusInfo>(
      valueListenable: nav.focusInfo,
      builder: (context, info, _) {
        final title = info.label ?? widget.fallback;
        if (title == null) return const SizedBox.shrink();
        if (title != _title) {
          _title = title;
          _change++;
        }
        // Larger text takes from the vertical padding, so the bar keeps
        // its height without cutting the letters off (05 §5.10).
        final scale = MediaQuery.textScalerOf(context).scale(1);
        return GlassPill(
          padding: EdgeInsets.symmetric(
            horizontal: RdSpace.xl,
            vertical: RdSpace.sm / scale,
          ),
          child: AnimatedSwitcher(
            duration: context.motion.fast,
            child: Text(
              title,
              key: ValueKey(_change),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleMedium,
            ),
          ),
        );
      },
    );
  }
}

/// The bell, with how many notices arrived since it was last opened.
class _Bell extends ConsumerWidget {
  const _Bell();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final unread = ref.watch(notificationLogProvider.select((l) => l.unread));
    final c = context.rd;
    return _Tap(
      label: unread == 0
          ? context.l10n.notificationsTitle
          : context.l10n.statusNotificationsUnread(unread),
      onTap: () => openShellPanel(context, ShellPanel.notifications),
      child: GlassPill(
        padding: EdgeInsets.symmetric(
          horizontal: unread == 0 ? RdSpace.md - 2 : RdSpace.sm,
          vertical: RdSpace.sm - 2,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            RdIconView(RdIcons.bell, size: 20, color: c.text),
            if (unread > 0) ...[
              const SizedBox(width: RdSpace.xs),
              Container(
                constraints: const BoxConstraints(minWidth: 20),
                height: 20,
                padding: const EdgeInsets.symmetric(horizontal: RdSpace.xs),
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  gradient: c.accent,
                  borderRadius: BorderRadius.circular(context.radii.pill),
                ),
                child: Text(
                  unread > 99 ? '99+' : '$unread',
                  style: context.text.labelSmall?.copyWith(
                    color: c.onAccent,
                    height: 1,
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

/// Network, battery and the clock in one pill; opens Quick Settings.
class _DevicePill extends ConsumerWidget {
  const _DevicePill();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final device = ref.watch(deviceStatusProvider);
    final network = device?.network ?? NetworkKind.unknown;
    final battery = device?.battery;
    final l = context.l10n;
    return _Tap(
      label: a11yList(l, [
        l.quickSettingsTitle,
        if (network != NetworkKind.unknown) networkLabel(l, network),
        if (battery != null) batteryLabel(l, battery),
        formatClock(l, DateTime.now()),
      ]),
      onTap: () => _send(context, NavCommand.panelRight),
      child: GlassPill(
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (network != NetworkKind.unknown) ...[
              NetworkIcon(network),
              const SizedBox(width: RdSpace.sm),
            ],
            if (battery != null) ...[
              BatteryIndicator(battery),
              const SizedBox(width: RdSpace.sm),
            ],
            const _Clock(),
          ],
        ),
      ),
    );
  }
}

/// The network the device uses. Unknown is never drawn.
class NetworkIcon extends StatelessWidget {
  const NetworkIcon(this.kind, {super.key});

  final NetworkKind kind;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final label = networkLabel(context.l10n, kind);
    final Widget icon = switch (kind) {
      NetworkKind.wifi => RdIconView(RdIcons.wifi, size: 18, color: c.text),
      NetworkKind.disconnected => RdIconView(
        RdIcons.wifiOff,
        size: 18,
        color: c.danger,
      ),
      NetworkKind.cellular => RdIconView(
        RdIcons.cellular,
        size: 18,
        color: c.text,
      ),
      NetworkKind.ethernet => RdIconView(
        RdIcons.ethernet,
        size: 18,
        color: c.text,
      ),
      NetworkKind.other ||
      NetworkKind.unknown => RdIconView(RdIcons.link, size: 18, color: c.text),
    };
    return Semantics(label: label, child: icon);
  }
}

/// The network in words, for screen readers.
String networkLabel(AppLocalizations l, NetworkKind kind) => switch (kind) {
  NetworkKind.wifi => l.networkWifi,
  NetworkKind.ethernet => l.networkWired,
  NetworkKind.cellular => l.networkMobile,
  NetworkKind.disconnected => l.networkNone,
  NetworkKind.other => l.networkOther,
  NetworkKind.unknown => l.networkUnknown,
};

/// The battery in words, for screen readers.
String batteryLabel(AppLocalizations l, BatteryInfo battery) => battery.charging
    ? l.batteryCharging(battery.percent)
    : l.batteryLevel(battery.percent);

/// The battery's level, and whether it charges.
class BatteryIndicator extends StatelessWidget {
  const BatteryIndicator(this.battery, {super.key});

  final BatteryInfo battery;

  /// At or under this, the battery shows as low.
  static const low = 20;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final lowNow = !battery.charging && battery.percent <= low;
    final (icon, color) = battery.charging
        ? (RdIcons.batteryCharging, c.success)
        : lowNow
        ? (RdIcons.batteryLow, c.danger)
        : (RdIcons.battery, c.text);
    return Semantics(
      label: batteryLabel(context.l10n, battery),
      excludeSemantics: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          RdIconView(icon, size: 18, color: color),
          const SizedBox(width: RdSpace.xxs),
          Text(
            context.l10n.batteryPercent(battery.percent),
            style: context.text.labelMedium?.copyWith(
              color: lowNow ? c.danger : c.textMuted,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ],
      ),
    );
  }
}

class _Clock extends StatefulWidget {
  const _Clock();

  @override
  State<_Clock> createState() => _ClockState();
}

class _ClockState extends State<_Clock> {
  Timer? _timer;
  DateTime _now = DateTime.now();

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 15), (_) {
      if (mounted) setState(() => _now = DateTime.now());
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Text(
      formatClock(context.l10n, _now),
      style: context.text.titleSmall?.copyWith(
        fontFeatures: const [FontFeature.tabularFigures()],
      ),
    );
  }
}
