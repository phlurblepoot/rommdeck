# RommDeck's built-in looks

The 13 looks RommDeck ships with (roadmap §9.6, item 1), as design records. Each file holds one look's design tokens in the shape of [07 §7.2](../07-themes-overlays.md#72-design-tokens): colours per mode, surface material, focus, typography, icons, motion preset and tile shape. `rd-theme` embeds RommDeck's theme data from these values.

The owner chose them from a style board of RommDeck-original directions on 2026-12-01:
- **Default:** `frost`.
- **Included:** `daybreak`, `sherbet`, `beacon`, `folio`, `marquee`, `amber`, `moss`, `afterglow`, `lagoon`, `mochi`, `graphite`, `gumball`.

All fonts are SIL Open Font License 1.1 families from Google Fonts. All icon sets are open-licence (MIT, ISC or Apache-2.0); each file names its package and version. Remix Icon (`marquee`, `gumball`) is pinned to 4.8.0, its last Apache-2.0 release: from 4.9.0 it ships under the restrictive "Remix Icon License v1.0" (see `NOTICE.md`). The `contrast` figures are WCAG 2 ratios checked when the looks were made: every text pair is AA or better, and `beacon` is AAA throughout.
