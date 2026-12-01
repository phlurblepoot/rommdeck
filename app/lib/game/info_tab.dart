import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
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
    final l = context.l10n;
    final f = facts;
    String list(List<String> v) => v.join(l.infoListSeparator);
    final developers = f?.developers ?? const <String>[];
    final publishers = f?.publishers ?? const <String>[];
    final companies = f?.companies ?? detail.companies;
    final files = f?.fileCount ?? detail.fileCount;
    final size = f?.sizeBytes ?? detail.sizeBytes;
    final rows = <(String, String)>[
      if ((f?.genres ?? detail.genres).isNotEmpty)
        (l.infoGenres, list(f?.genres ?? detail.genres)),
      if (developers.isNotEmpty)
        (l.infoDevelopers(developers.length), list(developers)),
      if (publishers.isNotEmpty)
        (l.infoPublishers(publishers.length), list(publishers)),
      if (developers.isEmpty && publishers.isEmpty && companies.isNotEmpty)
        (l.infoCompanies, list(companies)),
      if (f?.releaseDate != null)
        (l.infoReleased, formatIsoDate(l, f!.releaseDate))
      else if (detail.releaseYear != null)
        (l.infoReleased, '${detail.releaseYear}'),
      if ((f?.regions ?? detail.regions).isNotEmpty)
        (l.infoRegions, list(f?.regions ?? detail.regions)),
      if ((f?.languages ?? const []).isNotEmpty)
        (l.infoLanguages, list(f!.languages)),
      if (f?.playerCount != null) (l.infoPlayers, f!.playerCount!),
      if (f?.rating != null)
        (l.infoRating, l.infoRatingValue(f!.rating!.round())),
      if (f != null && f.fileName.isNotEmpty) (l.infoFile, f.fileName),
      (l.infoSize, l.infoSizeValue(formatBytes(l, size), files)),
      if (detail.player != null)
        (
          l.infoEmulator,
          detail.player!.installed
              ? detail.player!.name
              : l.infoEmulatorNotInstalled(detail.player!.name),
        ),
      if (detail.tile.lastPlayed != null)
        (l.infoLastPlayed, formatDateTime(l, detail.tile.lastPlayed)),
    ];

    final summary = _Card(
      id: 'info:summary',
      label: l.infoAboutGame(detail.tile.name),
      title: l.infoAbout,
      child: Text(
        detail.summary ?? l.infoNoDescription,
        style: context.text.bodyLarge?.copyWith(
          color: c.textMuted,
          height: 1.5,
        ),
      ),
    );
    final table = _Card(
      id: 'info:details',
      label: l.gameDetails,
      title: l.gameDetails,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final (k, v) in rows)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: MergeSemantics(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      // The label column grows with the text (05 §5.10).
                      width: MediaQuery.textScalerOf(context).scale(104),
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
          Semantics(
            header: true,
            child: Text(l.mediaScreenshots, style: context.text.titleMedium),
          ),
          const SizedBox(height: RdSpace.md),
          ScreenshotStrip(paths: detail.screenshotPaths, idPrefix: 'info:shot'),
        ],
        if (siblings.isNotEmpty) ...[
          const SizedBox(height: RdSpace.xl),
          Semantics(
            header: true,
            child: Text(l.infoOtherVersions, style: context.text.titleMedium),
          ),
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
      // A card of text: screen readers read what is in it.
      excludeChildSemantics: false,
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
            Semantics(
              header: true,
              child: Text(title, style: context.text.titleMedium),
            ),
            const SizedBox(height: RdSpace.sm),
            child,
          ],
        ),
      ),
    );
  }
}
