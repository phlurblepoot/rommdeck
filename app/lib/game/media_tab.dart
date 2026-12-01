import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';

/// The Media tab (design 05 §5.4): the screenshots RomM has, a gallery
/// viewer, and the trailer link when the metadata has one. The manual
/// viewer comes later.
class GameMediaTab extends StatelessWidget {
  const GameMediaTab({super.key, required this.detail, required this.facts});

  final GameDetail detail;
  final GameFacts? facts;

  @override
  Widget build(BuildContext context) {
    final shots = detail.screenshotPaths;
    final video = facts?.youtubeVideoId;
    if (shots.isEmpty && video == null) {
      return EmptyState(
        icon: RdIcons.image,
        title: context.l10n.mediaEmptyTitle,
        message: context.l10n.mediaEmptyMessage,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (video != null) ...[
          _VideoCard(videoId: video, name: detail.tile.name),
          const SizedBox(height: RdSpace.xl),
        ],
        if (shots.isNotEmpty) ...[
          SectionHeader(
            context.l10n.mediaScreenshots,
            trailing: '${shots.length}',
          ),
          LayoutBuilder(
            builder: (context, constraints) {
              final columns = (constraints.maxWidth / 300).floor().clamp(1, 4);
              return Wrap(
                spacing: RdSpace.md,
                runSpacing: RdSpace.md,
                children: [
                  for (var i = 0; i < shots.length; i++)
                    SizedBox(
                      width:
                          (constraints.maxWidth - RdSpace.md * (columns - 1)) /
                          columns,
                      child: _Shot(
                        id: 'media:shot:$i',
                        path: shots[i],
                        index: i,
                        onOpen: () => showScreenshots(context, shots, i),
                      ),
                    ),
                ],
              );
            },
          ),
        ],
      ],
    );
  }
}

/// A row of screenshots for the Info tab.
class ScreenshotStrip extends StatelessWidget {
  const ScreenshotStrip({
    super.key,
    required this.paths,
    required this.idPrefix,
  });

  final List<String> paths;
  final String idPrefix;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 150,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        itemCount: paths.length,
        separatorBuilder: (_, _) => const SizedBox(width: RdSpace.md),
        itemBuilder: (context, i) => SizedBox(
          width: 200,
          child: _Shot(
            id: '$idPrefix:$i',
            path: paths[i],
            index: i,
            onOpen: () => showScreenshots(context, paths, i),
          ),
        ),
      ),
    );
  }
}

class _Shot extends StatelessWidget {
  const _Shot({
    required this.id,
    required this.path,
    required this.index,
    required this.onOpen,
  });

  final String id;
  final String path;
  final int index;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    return NavFocusable(
      id: id,
      group: 'shots',
      label: context.l10n.mediaScreenshot(index + 1),
      confirmLabel: context.l10n.hintView,
      onConfirm: onOpen,
      radius: context.radii.md,
      child: AspectRatio(
        aspectRatio: 4 / 3,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(context.radii.md),
          child: ColoredBox(
            color: context.rd.chip,
            child: LayoutBuilder(
              builder: (context, c) => Image.file(
                File(path),
                // Art is decoration: the item's label says what it is.
                excludeFromSemantics: true,
                fit: BoxFit.cover,
                cacheWidth: c.maxWidth.isFinite
                    ? (c.maxWidth * MediaQuery.devicePixelRatioOf(context))
                          .round()
                    : null,
                gaplessPlayback: true,
                errorBuilder: (_, _, _) => Center(
                  child: RdIconView(RdIcons.image, color: context.rd.textFaint),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// A large viewer: Previous and Next page through, B closes.
Future<void> showScreenshots(
  BuildContext context,
  List<String> paths,
  int start,
) {
  return showRdDialog<void>(
    context,
    scopeId: 'dialog/screenshots',
    maxWidth: 1200,
    builder: (context, close) =>
        _Viewer(paths: paths, start: start, onClose: close),
  );
}

class _Viewer extends StatefulWidget {
  const _Viewer({
    required this.paths,
    required this.start,
    required this.onClose,
  });

  final List<String> paths;
  final int start;
  final VoidCallback onClose;

  @override
  State<_Viewer> createState() => _ViewerState();
}

class _ViewerState extends State<_Viewer> {
  late int _index = widget.start;

  void _step(int by) =>
      setState(() => _index = (_index + by).clamp(0, widget.paths.length - 1));

  @override
  Widget build(BuildContext context) {
    final n = widget.paths.length;
    return RdDialogBody(
      title: context.l10n.mediaScreenshotOf(_index + 1, n),
      icon: RdIcons.image,
      content: AnimatedSwitcher(
        duration: context.motion.medium,
        child: ClipRRect(
          key: ValueKey(_index),
          borderRadius: BorderRadius.circular(context.radii.md),
          child: Image.file(
            File(widget.paths[_index]),
            // Art is decoration: the item's label says what it is.
            excludeFromSemantics: true,
            fit: BoxFit.contain,
            gaplessPlayback: true,
            errorBuilder: (_, _, _) => const SizedBox(height: 200),
          ),
        ),
      ),
      actions: [
        RdButton(
          id: 'prev',
          label: context.l10n.commonPrevious,
          icon: RdIcons.back,
          onPressed: _index > 0 ? () => _step(-1) : null,
        ),
        RdButton(
          id: 'next',
          label: context.l10n.commonNext,
          icon: RdIcons.forward,
          autofocus: true,
          onPressed: _index < n - 1 ? () => _step(1) : null,
        ),
        RdButton(
          id: 'close',
          label: context.l10n.hintClose,
          kind: RdButtonKind.primary,
          onPressed: widget.onClose,
        ),
      ],
    );
  }
}

class _VideoCard extends ConsumerWidget {
  const _VideoCard({required this.videoId, required this.name});

  final String videoId;
  final String name;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final url = 'https://www.youtube.com/watch?v=$videoId';
    final l = context.l10n;
    void toast(NoticeLevel level, LocalizedText text) =>
        ref.read(toastProvider.notifier).showText(level, text);
    return Container(
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: Row(
        children: [
          Container(
            width: 56,
            height: 56,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              gradient: c.accent,
            ),
            child: RdIconView(RdIcons.video, color: c.onAccent, size: 28),
          ),
          const SizedBox(width: RdSpace.lg),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l.mediaTrailer, style: context.text.titleMedium),
                const SizedBox(height: 2),
                Text(
                  url,
                  style: context.text.bodySmall?.copyWith(color: c.textMuted),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ],
            ),
          ),
          const SizedBox(width: RdSpace.md),
          RdButton(
            id: 'media:video',
            label: l.mediaWatch,
            icon: RdIcons.play,
            kind: RdButtonKind.primary,
            navLabel: l.mediaWatchTrailerOf(name),
            semanticLabel: l.mediaWatchTrailerOf(name),
            onPressed: () async {
              if (!await openExternalUrl(url)) {
                await Clipboard.setData(ClipboardData(text: url));
                toast(NoticeLevel.info, (l) => l.mediaLinkCopiedNoBrowser);
              }
            },
          ),
          const SizedBox(width: RdSpace.sm),
          RdIconButton(
            id: 'media:video-copy',
            icon: RdIcons.link,
            label: l.mediaCopyLink,
            onPressed: () async {
              await Clipboard.setData(ClipboardData(text: url));
              toast(NoticeLevel.success, (l) => l.mediaLinkCopied);
            },
          ),
        ],
      ),
    );
  }
}

/// Opens an http(s) link in the system browser: Android's glue on Android,
/// the desktop's own opener elsewhere. False when nothing took it.
Future<bool> openExternalUrl(String url) async {
  final uri = Uri.tryParse(url);
  if (uri == null || !(uri.scheme == 'https' || uri.scheme == 'http')) {
    return false;
  }
  try {
    if (Platform.isAndroid) {
      await const MethodChannel('dev.rommdeck/platform')
          .invokeMethod<void>('openUrl', url);
      return true;
    }
    final (cmd, args) = Platform.isWindows
        ? ('rundll32', ['url.dll,FileProtocolHandler', url])
        : Platform.isMacOS
        ? ('open', [url])
        : ('xdg-open', [url]);
    await Process.start(cmd, args, mode: ProcessStartMode.detached);
    return true;
  } on Object {
    return false;
  }
}
