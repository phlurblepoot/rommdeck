import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/glass.dart';
import '../theme/rd_icons.dart';

/// Shown while a game runs (`SessionStarted` → `SessionEnded`).
class NowPlayingOverlay extends ConsumerWidget {
  const NowPlayingOverlay({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final session = ref.watch(sessionProvider);
    return AnimatedSwitcher(
      duration: context.motion.slow,
      switchInCurve: Curves.easeOutCubic,
      transitionBuilder: (child, animation) => FadeTransition(
        opacity: animation,
        child: ScaleTransition(
          scale: Tween(begin: 1.04, end: 1.0).animate(animation),
          child: child,
        ),
      ),
      child: session == null
          ? const SizedBox.shrink(key: ValueKey('idle'))
          : _NowPlaying(key: ValueKey(session.gameId), session: session),
    );
  }
}

class _NowPlaying extends ConsumerStatefulWidget {
  const _NowPlaying({super.key, required this.session});

  final PlaySession session;

  @override
  ConsumerState<_NowPlaying> createState() => _NowPlayingState();
}

class _NowPlayingState extends ConsumerState<_NowPlaying> {
  Timer? _ticker;

  @override
  void initState() {
    super.initState();
    _ticker = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _ticker?.cancel();
    super.dispose();
  }

  String _elapsed() {
    final d = DateTime.now().difference(widget.session.started);
    final m = d.inMinutes;
    final s = d.inSeconds % 60;
    return '$m:${s.toString().padLeft(2, '0')}';
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final detail = ref.watch(gameDetailProvider(widget.session.gameId)).value;
    final tile = detail?.tile;
    final color = tile == null ? context.rd.accentMid : Color(tile.color);
    void hide() => ref.read(sessionProvider.notifier).dismiss();
    return NavScope(
      scopeId: 'now-playing',
      modal: true,
      remember: false,
      onCommand: (command) {
        if (command == NavCommand.back) {
          hide();
          return true;
        }
        return false;
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          ColoredBox(color: c.scrim),
          DecoratedBox(
            decoration: BoxDecoration(
              gradient: RadialGradient(
                radius: 0.9,
                colors: [
                  color.withValues(alpha: 0.55),
                  color.withValues(alpha: 0),
                ],
              ),
            ),
          ),
          Center(
            child: Padding(
              padding: const EdgeInsets.all(RdSpace.xl),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 520),
                child: GlassPanel(
                  strong: true,
                  padding: const EdgeInsets.all(RdSpace.xl),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      SizedBox(
                        width: 160,
                        height: 160,
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(context.radii.lg),
                          child: CoverArt(
                            name: tile?.name ?? '',
                            color: color,
                            coverPath: tile?.coverPath,
                            platformSlug: tile?.platformSlug,
                          ),
                        ),
                      ),
                      const SizedBox(height: RdSpace.lg),
                      Text(
                        'NOW PLAYING',
                        style: context.text.labelLarge?.copyWith(
                          color: c.textMuted,
                          letterSpacing: 2,
                        ),
                      ),
                      const SizedBox(height: RdSpace.xs),
                      Text(
                        tile?.name ?? 'Your game',
                        textAlign: TextAlign.center,
                        style: context.text.headlineMedium,
                      ),
                      if (tile != null)
                        Text(
                          tile.platformName,
                          style: context.text.titleMedium?.copyWith(
                            color: c.textMuted,
                          ),
                        ),
                      const SizedBox(height: RdSpace.lg),
                      Text(
                        _elapsed(),
                        style: context.text.displaySmall?.copyWith(
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                      const SizedBox(height: RdSpace.md),
                      Text(
                        'RommDeck syncs your save to RomM when you quit the game.',
                        textAlign: TextAlign.center,
                        style: context.text.bodyMedium?.copyWith(
                          color: c.textMuted,
                        ),
                      ),
                      const SizedBox(height: RdSpace.xl),
                      RdButton(
                        id: 'hide',
                        label: 'Hide',
                        icon: RdIcons.close,
                        autofocus: true,
                        onPressed: hide,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
