import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/rd_icons.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import 'game_format.dart';
import 'media_tab.dart';

/// The Info tab (design 05 §5.4): the summary, the details (genres,
/// developer, publisher, release date, regions, file name and size), the
/// screenshots, and other versions of the game on RomM.
class GameInfoTab extends StatelessWidget {
  const GameInfoTab({
    super.key,
    required this.detail,
    required this.facts,
    required this.onOpenSibling,
  });

  final GameDetail detail;
  final GameFacts? facts;
  final ValueChanged<GameSibling> onOpenSibling;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final f = facts;
    String list(List<String> v) => v.join(', ');
    final developers = f?.developers ?? const <String>[];
    final publishers = f?.publishers ?? const <String>[];
    final companies = f?.companies ?? detail.companies;
    final files = f?.fileCount ?? detail.fileCount;
    final size = f?.sizeBytes ?? detail.sizeBytes;
    final rows = <(String, String)>[
      if ((f?.genres ?? detail.genres).isNotEmpty)
        ('Genres', list(f?.genres ?? detail.genres)),
      if (developers.isNotEmpty)
        (developers.length == 1 ? 'Developer' : 'Developers', list(developers)),
      if (publishers.isNotEmpty)
        (publishers.length == 1 ? 'Publisher' : 'Publishers', list(publishers)),
      if (developers.isEmpty && publishers.isEmpty && companies.isNotEmpty)
        ('Companies', list(companies)),
      if (f?.releaseDate != null)
        ('Released', formatDate(f!.releaseDate))
      else if (detail.releaseYear != null)
        ('Released', '${detail.releaseYear}'),
      if ((f?.regions ?? detail.regions).isNotEmpty)
        ('Regions', list(f?.regions ?? detail.regions)),
      if ((f?.languages ?? const []).isNotEmpty)
        ('Languages', list(f!.languages)),
      if (f?.playerCount != null) ('Players', f!.playerCount!),
      if (f?.rating != null) ('Rating', '${f!.rating!.round()} / 100'),
      if (f != null && f.fileName.isNotEmpty) ('File', f.fileName),
      (
        'Size',
        '${formatBytes(size)} in $files ${files == 1 ? 'file' : 'files'}',
      ),
      if (detail.player != null)
        (
          'Emulator',
          '${detail.player!.name}${detail.player!.installed ? '' : ' (not installed)'}',
        ),
      if (detail.tile.lastPlayed != null)
        ('Last played', formatDateTime(detail.tile.lastPlayed)),
    ];

    final summary = _Card(
      id: 'info:summary',
      label: 'About ${detail.tile.name}',
      title: 'About',
      child: Text(
        detail.summary ?? 'No description on RomM yet.',
        style: context.text.bodyLarge?.copyWith(
          color: c.textMuted,
          height: 1.5,
        ),
      ),
    );
    final table = _Card(
      id: 'info:details',
      label: 'Details',
      title: 'Details',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final (k, v) in rows)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 104,
                    child: Text(
                      k,
                      style: context.text.bodyMedium?.copyWith(
                        color: c.textMuted,
                      ),
                    ),
                  ),
                  Expanded(
                    child: Text(
                      v,
                      style: context.text.bodyMedium?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
    final siblings = f?.siblings ?? const <GameSibling>[];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, constraints) => constraints.maxWidth >= 860
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(flex: 3, child: summary),
                    const SizedBox(width: RdSpace.lg),
                    Expanded(flex: 2, child: table),
                  ],
                )
              : Column(
                  children: [
                    summary,
                    const SizedBox(height: RdSpace.lg),
                    table,
                  ],
                ),
        ),
        if (detail.screenshotPaths.isNotEmpty) ...[
          const SizedBox(height: RdSpace.xl),
          Text('Screenshots', style: context.text.titleMedium),
          const SizedBox(height: RdSpace.md),
          ScreenshotStrip(paths: detail.screenshotPaths, idPrefix: 'info:shot'),
        ],
        if (siblings.isNotEmpty) ...[
          const SizedBox(height: RdSpace.xl),
          Text('Other versions on RomM', style: context.text.titleMedium),
          const SizedBox(height: RdSpace.md),
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            children: [
              for (final s in siblings)
                RdButton(
                  id: 'sibling:${s.id}',
                  label: s.name,
                  icon: RdIcons.tag,
                  onPressed: () => onOpenSibling(s),
                ),
            ],
          ),
        ],
      ],
    );
  }
}

/// A focusable card, so a controller can scroll to it.
class _Card extends StatelessWidget {
  const _Card({
    required this.id,
    required this.label,
    required this.title,
    required this.child,
  });

  final String id;
  final String label;
  final String title;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return NavFocusable(
      id: id,
      label: label,
      focusScale: 1.01,
      radius: context.radii.lg,
      child: Container(
        width: double.infinity,
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: context.text.titleMedium),
            const SizedBox(height: RdSpace.sm),
            child,
          ],
        ),
      ),
    );
  }
}
