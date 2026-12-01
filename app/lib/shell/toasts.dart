import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';

/// Toasts for `Notice` events, stacked at the top centre.
class ToastHost extends ConsumerWidget {
  const ToastHost({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final toasts = ref.watch(toastProvider);
    return IgnorePointer(
      ignoring: toasts.isEmpty,
      child: Align(
        alignment: Alignment.topCenter,
        child: Padding(
          padding: const EdgeInsets.only(top: 68),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final t in toasts) _Toast(key: ValueKey(t.id), toast: t),
            ],
          ),
        ),
      ),
    );
  }
}

class _Toast extends ConsumerStatefulWidget {
  const _Toast({super.key, required this.toast});

  final ToastMessage toast;

  @override
  ConsumerState<_Toast> createState() => _ToastState();
}

class _ToastState extends ConsumerState<_Toast>
    with SingleTickerProviderStateMixin {
  late final AnimationController _in = AnimationController(
    vsync: this,
    duration: context.motion.medium,
  )..forward();
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _timer = Timer(const Duration(seconds: 4), _dismiss);
  }

  Future<void> _dismiss() async {
    if (!mounted) return;
    await _in.reverse();
    if (mounted) ref.read(toastProvider.notifier).dismiss(widget.toast.id);
  }

  @override
  void dispose() {
    _timer?.cancel();
    _in.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final (icon, color) = switch (widget.toast.level) {
      NoticeLevel.info => (RdIcons.infoFilled, c.info),
      NoticeLevel.success => (RdIcons.checkCircle, c.success),
      NoticeLevel.warning => (RdIcons.warningFilled, c.warning),
      NoticeLevel.error => (RdIcons.errorFilled, c.danger),
    };
    final curved = CurvedAnimation(
      parent: _in,
      curve: Curves.easeOutBack,
      reverseCurve: Curves.easeIn,
    );
    // Screen readers announce a toast when it appears.
    final toast = FadeTransition(
      opacity: _in,
      child: SlideTransition(
        position: Tween(
          begin: const Offset(0, -0.4),
          end: Offset.zero,
        ).animate(curved),
        child: Padding(
          padding: const EdgeInsets.only(bottom: RdSpace.sm),
          child: GestureDetector(
            onTap: _dismiss,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 560),
              child: GlassPanel(
                strong: true,
                radius: context.radii.pill,
                padding: const EdgeInsets.symmetric(
                  horizontal: RdSpace.lg,
                  vertical: RdSpace.md,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    RdIconView(icon, color: color, size: 22),
                    const SizedBox(width: RdSpace.sm),
                    Flexible(
                      child: Text(
                        widget.toast.text(context.l10n),
                        style: context.text.bodyLarge?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
    return Semantics(container: true, liveRegion: true, child: toast);
  }
}
