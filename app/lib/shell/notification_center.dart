import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import '../widgets/rd_icon_view.dart';
import 'panels.dart';
import 'shell_state.dart';

/// The bell: recent notices, newest first (design 05 §5.1). Every toast
/// lands here and stays after it fades.
Future<Object?> showNotificationCenter(BuildContext context) {
  ProviderScope.containerOf(
    context,
    listen: false,
  ).read(notificationLogProvider.notifier).markRead();
  return showShellPanel(
    context,
    scopeId: 'panel/notifications',
    side: PanelSide.right,
    title: context.l10n.notificationsTitle,
    icon: RdIcons.bell,
    builder: (context, close) => const NotificationCenter(),
  );
}

class NotificationCenter extends ConsumerWidget {
  const NotificationCenter({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final log = ref.watch(notificationLogProvider);
    final c = context.rd;
    if (log.entries.isEmpty) {
      return PanelNote(context.l10n.notificationsEmpty, icon: RdIcons.bell);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final e in log.entries)
          PanelRow(
            id: 'note:${e.id}',
            title: e.text(context.l10n),
            subtitle: formatClock(context.l10n, e.at),
            icon: switch (e.level) {
              NoticeLevel.info => RdIcons.infoFilled,
              NoticeLevel.success => RdIcons.checkCircle,
              NoticeLevel.warning => RdIcons.warningFilled,
              NoticeLevel.error => RdIcons.errorFilled,
            },
            iconColor: switch (e.level) {
              NoticeLevel.info => c.info,
              NoticeLevel.success => c.success,
              NoticeLevel.warning => c.warning,
              NoticeLevel.error => c.danger,
            },
          ),
        PanelButton(
          id: 'notes:clear',
          label: context.l10n.notificationsClearAll,
          icon: RdIcons.delete,
          onPressed: ref.read(notificationLogProvider.notifier).clear,
        ),
      ],
    );
  }
}
