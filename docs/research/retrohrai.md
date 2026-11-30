# RetroHrai! research: overlays, themes, UI and animation

Research date: 2026-11-30. Latest RetroHrai! release at that date: **v0.6.0** (6 Oct 2026).

## 0. Scope, sources and legal note

RetroHrai! is proprietary. Its README says "Redistribution, modification, or reverse engineering is not permitted." Nothing below comes from the APK. Every finding comes from public material:

| Source | What it gave us |
|---|---|
| `retrohrai/Releases` repo (cloned to `/home/user/retrohrai/releases`, full git history fetched) | README (current and older versions), `catalog.json` and its history, privacy policy, 3 demo GIFs, release tags v0.1.1 to v0.6.0 |
| `retrohrai/Themes` repo (cloned to `/home/user/retrohrai/themes`) | `repo-index.json`, 4 theme folders, every `theme.json`, 3 canvas layout JSONs, asset files and their zips (listed, not redistributed) |
| GitHub release notes (read through WebFetch, since curl to GitHub releases is blocked here) | Feature timeline, overlay editor/library history, setting names |
| GitHub issues #78, #79, #83 (WebFetch) | User reports about overlay behaviour |
| Google Play listing | Description, rating, installs, 5 store screenshots |
| `retrohrai.app` (the developer's website, public JS and media) | Feature copy, credits, and the site's own `GameCartridge` / `GameDisc` web components, which show the cover + mask + overlay model in code |
| gardinerbryant.com interview "Just Play: The Story Behind RetroHrai!" | Design philosophy, launch animation origin |
| YouTube oEmbed titles and public thumbnails for the RetroHrai! channel | Video list; a few frames of the v0.3.2 "Overlays Guide" video (the watch pages themselves were rate-limited, so the guide's narration was not available) |

Labels used in this report:
- **Observed**: seen directly in a file, JSON, GIF frame or screenshot.
- **Documented**: stated in release notes, README, store listing or website copy.
- **Inferred**: my reading of the evidence. Treat these as hypotheses.

Images saved for reference (all in `/home/user/research/images/retrohrai/`):

| File | Content |
|---|---|
| `01_screens_overview.png` | One still from each demo GIF: game carousel (v0.3), platform grid (v0.4), disc-overlay carousel (v0.4) |
| `02_carousel_tilt_sequence.png` | Six crops of the focused card across the v0.3 GIF, showing the 3D tilt wobble |
| `03_disc_spin_sequence.png` | 14 crops, every 0.63 s, of the PSP disc overlay rotating |
| `04_chrome_bars_zoom.png` | 2x zoom of the top bar and action bar in the v0.4 and v0.3 GIFs |
| `05_canvas_layout_schematic.png` | Original diagram of the Retroflix canvas layouts (48x24 grid) drawn from the JSON |
| `06_overlay_layer_model_schematic.png` | Original diagram of the cover, mask and overlay stack (shapes drawn from scratch, no RetroHrai art) |

Raw extracted frames and contact sheets are in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/frames/retrohrai/` (scratch, may be cleared).

---

## 1. What RetroHrai! is

- Android launcher/frontend for emulators and native games. Android 8.0+. Developed solo by "Maks" (Ukraine), published on Play as **"RetroHrai! Launcher" by Partly Cloudy Apps**, category Personalization, 4.7 stars from 154 reviews, 10K+ installs, last updated 6 Oct 2026. (Documented.)
- Tested mainly on Retroid Pocket 5 and AYN Thor (a dual-screen handheld). Single screen, dual screen, portrait and landscape. (Documented.)
- Local-first: no accounts, data on device, Firebase Analytics for anonymous stats. (Documented.)
- Release cadence (dates from tags and README history): v0.2.0 Dec 2025, v0.3.0 23 Dec 2025, v0.3.1 Jan 2026, v0.3.2 11 Feb 2026, v0.4.0 19 Mar 2026, v0.4.1 27 Mar, v0.4.2 14 Apr, v0.5.0 29 May, v0.5.1 15 Jun, v0.6.0 6 Oct 2026, with alpha builds in between.
- Built-in cartridge and disc overlay art is credited on the website to **Víctor Redondo** (ko-fi "vdevaporeta"). Pixel-art backgrounds in the demo GIFs are by **Anas Abdin**. (Documented.)
- Design intent, from the interview: games should look like "real physical cartridges"; the first version already had cover overlays, and the launch animation shows the cartridge spinning and sliding into a virtual slot. Inspirations named: Daijishō's platform browser and its own early carousel. Philosophy: defaults should work untouched, and every tinkerer option must not burden minimalists.

---

## 2. Overlay system in detail

### 2.1 What an "overlay" is in RetroHrai!

RetroHrai! uses the word for three different things. Only the first is the feature the user likes.

1. **Game card overlays** (the customizable ones). A PNG frame drawn over the game's cover art on the browsing card, so the cover looks like a physical object: a DS/3DS/Switch/GBA/SNES cartridge with the cover in the label window, a PSP UMD shell, a PS2 or GameCube disc, a PS1 jewel case. Introduced in v0.2.0 as "Game card overlays ... with default cartridge presets". (Documented and observed.)
2. **Decoration/badge overlays**. The same mechanism used for a corner badge on a full-bleed cover. The community Retroflix theme ships 47 of these: a red ribbon with the platform logo in the top-right of each 2:3 cover. (Observed in the Themes repo.)
3. **System overlays**. Unrelated HUDs: volume/brightness pop-ups, the in-game floating overlay, the global search overlay. These are UI layers, not artwork. (Documented.)

Not part of RetroHrai!: in-game bezels around the emulator picture, and device-frame mockups. Those belong to the emulators. Nothing in the public material suggests RetroHrai! manages them.

### 2.2 The rendering model: cover + mask + overlay

Evidence comes from three places that agree:

- **Release notes**: v0.4.1 added "png masks that can be uploaded during overlay setup per platform" and said "Default presets will be automatically bundled and applied together with their masks". v0.3.2 added "mask roundness, spin toggle, and aspect ratio preservation". v0.4.1 added a "Fill Empty Space" toggle "to fill in the empty space created by cover art and overlay aspect ratio mismatch".
- **The developer's website** re-implements the cards for its landing page. Its `GameCartridge` component takes `coverSrc`, `overlaySrc`, `maskSrc`, `coverBlur`, `width` (default 72) and `height` (default 88). `GameDisc` takes `coverSrc`, `overlaySrc`, `maskSrc`, `spinCover`, `coverBlur`, `size` and `holeColor`. The website's platform table marks each platform's `mediaType` as `cartridge` or `disc` and gives an `overlayPath` plus an optional `maskPath` (NDS, PSP and PS2 have masks; GBA, SNES and PS1 have none).
- **The website's media files**: overlay and mask are the **same canvas size** (630x630 for the samples). The overlay is opaque where the shell is, fully transparent in the label/disc window, and **partly transparent where gloss is baked in** (60% of the PS2 disc overlay's pixels are semi-transparent: rainbow rim and sheen). The mask is a white silhouette whose alpha marks where the cover may appear (DS label shape with its top notch; a full circle for the UMD; an annulus with a centre hole for the PS2 disc). A product-code-style string is printed into the label area of the overlay art itself, so "LA-H-..." style text on cartridges is baked art, not generated text.

Compositing order (see `06_overlay_layer_model_schematic.png`):

1. **Cover layer**: the scraped cover is scaled to cover the mask's bounding box and centre-cropped ("object-cover"). With no mask, the website falls back to a fixed rectangle at left 10%, top 4%, width 80%, height 73% with 4px rounded corners. That fallback looks like the old pre-mask behaviour. (Observed in site code; inferred for the app.)
2. **Mask**: alpha-multiplies the cover so nothing leaks outside the window. "Mask roundness" (v0.3.2) predates PNG masks and is probably a corner radius on the rectangular window. (Inferred.)
3. **Optional spin**: the masked cover rotates while the overlay stays fixed. In the v0.4 demo the UMD's centre "UMD" label stays upright while the art turns under it, which shows that the label belongs to the overlay layer. (Observed.)
4. **Overlay frame**: drawn on top, including any baked highlights, labels and logos.
5. **Card-level effects** apply to the composite: focus outline, focus scale, 3D tilt, and the launch animation.

### 2.3 Field-by-field schema

#### 2.3.1 Overlay entries inside a theme (`theme.json` → `overlays`). Observed.

Only Retroflix ships overlays. Its structure:

```json
"overlays": {
  "platforms": {
    "psp": {
      "image": "overlays/psp.png",
      "config": {
        "enabled": true,
        "coverAspectRatio": 0.6666667,
        "frameAspectRatio": 0.66796875
      }
    },
    "android": {
      "image": "overlays/android.png",
      "config": {
        "enabled": true,
        "coverAspectRatio": 0.6666667,
        "preserveAspectRatio": false,
        "fit": "letterbox"
      }
    }
  }
}
```

| Field | Type | Seen values | Meaning |
|---|---|---|---|
| `overlays.platforms` | map: platform id → entry | 47 keys | Overlays are keyed by platform id. Themes have no per-game overlays (per-game is a user setting). |
| `image` | path in the zip | `overlays/<id>.png` (600x900 RGBA) | The frame PNG. |
| `config.enabled` | bool | `true` | Whether the overlay is active for that platform. |
| `config.coverAspectRatio` | float (w/h) | `0.6666667` (2:3) | Aspect of the cover slot. Probably what sizes the card and the cover rect. (Inferred.) |
| `config.frameAspectRatio` | float (w/h) | `0.66796875` (exactly 171/256, i.e. 684x1024) | Aspect of the overlay frame. When it differs from `coverAspectRatio` there is empty space, which the v0.4.1 "Fill Empty Space" toggle fills. (Inferred.) |
| `config.preserveAspectRatio` | bool | `false` (Android only) | v0.3.2 "aspect ratio preservation": keep the cover's own aspect rather than stretching it to the slot. (Inferred.) |
| `config.fit` | enum string | `"letterbox"` (Android only) | How the cover fits the slot. Android's covers are often square app icons, so they are letterboxed into the 2:3 card. Other values are unknown, probably crop/fill. (Inferred.) |

46 of the 47 Retroflix entries share the identical 2:3 config. Only `android` differs.

**Not present in the public theme JSON**, though the release notes say these controls exist in the app's overlay setup or editor: the mask PNG, mask roundness, spin toggle (moved in v0.6.0 to the platform Appearance tab as "Spin cover art", working with or without an overlay), Fill Empty Space, and overlay "insets" (v0.4.0 mentions "better overlay insets in the Grid view"). Either the theme export does not carry them yet, or Retroflix did not use them. Nobody outside the app can confirm which.

**Not supported anywhere in the public evidence**: multiple stacked layers, per-layer blend modes, procedural shadows or reflections (all gloss is baked into the PNG), text slots (title or code generated onto the label), per-overlay colour tinting, anchor points, or per-overlay animation curves. The overlay customisation that impresses users comes from the asset pair (frame + mask), the aspect/fit controls, spin, the preset library and per-game assignment. It does not come from a deep parametric layer editor.

#### 2.3.2 Overlay library and editor (v0.6.0). Documented, UI not seen.

- "Reworked platform-level overlay selection with a new library and editor."
- "Create your own personal overlay library: save, name, duplicate, edit and reuse overlay presets anywhere."
- "Set per-game overlay overrides from the new Cover & Overlay tab in Game Options menu."
- v0.6.0-alpha06: "Overlay editor previews improved"; "Outline rendering fixed when an overlay is applied".
- A preset is a named bundle of the PNG frame, the optional mask and the settings above. (Inferred from the notes.)

The v0.3.2 "Overlays Guide" video on the RetroHrai! YouTube channel (`eGQ2Bmj0PJM`) and the v0.6.0 video "Themes Come True!" (`pIoQ9zlKJmw`) are the best way to see the editor screens. Their pages were rate-limited from this machine.

### 2.4 Assignment rules

| Level | How | Source |
|---|---|---|
| Built-in default presets | Shipped with the app, cartridge and disc art by Víctor Redondo, masks bundled | v0.2.0, v0.4.1 notes; website credit |
| Theme-provided | `theme.json → overlays.platforms.<id>` | Themes repo |
| Per-platform choice | Platform settings → overlay picker from the library | v0.6.0 |
| Per-game override | Game Options → "Cover & Overlay" tab | v0.6.0 |
| Mixed collections | Each card keeps its own platform's overlay (All Games shows 3DS carts, Switch carts, PS1 cases and GameCube/PS2 discs side by side) | Play screenshot 1 (observed) |
| Related per-platform options | Spin cover art (Appearance tab), disable launch animation per platform | v0.6.0 |
| Cover source preference | Batch scraping can prefer Covers, 3D boxes, Physical media or Mixes. Physical media (disc scans) pairs naturally with disc overlays and spin. | v0.6.0 |

### 2.5 Overlay feature timeline

| Version | Change |
|---|---|
| v0.2.0 (Dec 2025) | Game card overlays with default cartridge presets |
| v0.3.0 | Optional 3D active-card animation |
| v0.3.2 (Feb 2026) | "Enhanced Custom Overlay Controls": mask roundness, spin toggle, aspect ratio preservation. Overlays Guide video. |
| v0.4.0 (Mar 2026) | Better overlay insets in Grid view; better outline rendering with overlays |
| v0.4.1 | PNG masks per platform; presets bundle masks; "Fill Empty Space" toggle |
| v0.5.0 | "Disable launch animation" (the cartridge-spin animation before a game starts) |
| v0.6.0 (Oct 2026) | Overlay library and editor; per-game overrides; "Spin cover art" moved to the platform Appearance tab and works without an overlay; launch animation selector adds a CD-disc animation and an Off option |

### 2.6 Known rough edges (GitHub issues, no developer replies visible)

- **#79 "some suggestions for Overlay"** (1 Mar 2026, before v0.4.1). Card dimensions followed the cover ("boxart") aspect, not the cartridge's. Short cartridges (GBA) left a gap compared with tall ones (Switch). Art was not clipped to the overlay. The user asked for fixed overlay dimensions, centring, and an overlay acting as a crop/mask. v0.4.1's masks and Fill Empty Space appear to answer part of this.
- **#83 "Card Outline Breaks when Using Overlays"**: the focus outline traced only the visible overlay pixels and broke at rounded corners. Fixed in v0.6.0-alpha06 per the notes.
- **#78 "Sometimes overlay is not visible"** until restart.

Lesson for us: decide early whether the **card box** comes from the overlay frame or from the cover. Give outline and shadow a defined shape (the mask or the frame's alpha hull) rather than the raw pixels.

### 2.7 Inventory: how many overlays and themes exist

- **Themes in the official repo: 4.** `retro-v0.5.0`, `nature-v0.4.0`, `retroflix` (community, by GiuPhoenix), `console-logos-redrawn` (Dan Patrick's logos).
- **Theme-distributed overlay sets: 1** (Retroflix) with **47 platform overlays**: 3do, 3ds, android, arduboy, c64, cps1, cps2, cps3, dos, dreamcast, fbneo, gamegear, gb, gba, gbc, gc, genesis, gw, mame, master, megaduck, moonlight, msx, n64, nds, nes, pico8, pokemini, ps2, ps3, psp, psx, saturn, sega32x, segacd, snes, steam, switch, vectrex, virtualboy, vita, wii, wiiu, windows, wsc, xbox, xbox360.
- **Built-in presets**: not countable from public data. Observed in GIFs and screenshots: NDS and 3DS cartridge, Switch cartridge, GBA cartridge, SNES cartridge (website), PSP UMD, PS1 jewel case, PS2 disc, GameCube mini-disc.
- **Asset counts across themes**: 106 logos (console-logos-redrawn), 79 logos + 78 icons + 78 backgrounds (Retroflix), 22 backgrounds + 18 logos (Nature), 5 backgrounds + 28 icons (Retro). The union of platform ids across all themes is **116**, including 4 pseudo-platforms for collections.

### 2.8 Why it feels detailed, in one paragraph

The frames are high-quality, platform-accurate photographic art with baked lighting. A separate mask clips the cover so it reads as a printed label or a disc print. Each platform has its own aspect handling, so carts, cases and discs keep their real proportions. The cover can spin inside a disc shell. All of this applies per platform, overrides per game, and is saved as reusable named presets. Card-level motion (focus scale, slow 3D wobble, launch animation into a slot) sells the physical-object illusion. Most of the "detail" lives in the art and in sensible per-platform defaults. The parameter surface stays small.

---

## 3. Theme system

### 3.1 Distribution chain

```
App ──fetch──> https://raw.githubusercontent.com/retrohrai/Releases/main/catalog.json   (fixed URL)
        catalog.json (schemaVersion 2) ──> repos[].indexUrl
                         └─> https://raw.githubusercontent.com/retrohrai/Themes/main/repo-index.json (schemaVersion 1)
                                     └─> themes[].downloadUrl  (zip, verified by sizeBytes + sha256)
                                                 └─> theme.json + asset folders inside the zip
```

#### `catalog.json` (Releases repo)

History shows two schema versions:
- **v1** (21 Jun to 27 Jul 2026): `{"schemaVersion":1,"themes":[...]}`, with themes inline and each zip hosted in its own repo (`retrohrai/v0.5.0-retro-theme`, `retrohrai/v0.4.0-nature-theme`).
- **v2** (27 Jul 2026, current): a list of repositories, which makes room for third-party theme repos, much like F-Droid repos.

```json
{ "schemaVersion": 2,
  "repos": [ { "name": "RetroHrai Official",
               "indexUrl": "https://raw.githubusercontent.com/retrohrai/Themes/main/repo-index.json" } ] }
```

| Field | Type | Meaning |
|---|---|---|
| `schemaVersion` | int | 2 = repo list |
| `repos[].name` | string | Display name of the repo |
| `repos[].indexUrl` | URL | Repo index to fetch |

#### `repo-index.json` (Themes repo, `schemaVersion: 1`)

| Field | Type | Example | Notes |
|---|---|---|---|
| `schemaVersion` | int | 1 | |
| `themes[]` | array | 4 entries | |
| `.id` | string | `retroflix` | Matches `theme.json` id and folder name |
| `.name` | string | `Retroflix` | |
| `.author` | string | `GiuPhoenix` | |
| `.description` | string | "Theme inspired by Netflix and Smart TV interfaces." | Catalog text. Can differ from the zip's `theme.json` description, as it does for console-logos. |
| `.version` | int | 1 | Theme revision, used for update checks (inferred) |
| `.contains[]` | enum list | `BACKGROUNDS`, `ICONS`, `LOGOS`, `OVERLAYS` | Content badges. No `FONT`, `CANVAS` or `WALLPAPER` value appears yet. |
| `.hasSettingsPreset` | bool | true | Whether installing it changes settings (logo-only packs say false) |
| `.previewImageUrl` | URL | `.../screenshot1.png` | Card thumbnail |
| `.screenshots[]` | URLs | 1 or 2 images, 1920x1080 | Details page |
| `.downloadUrl` | URL | `.../retroflix/retroflix.zip` | |
| `.sizeBytes` | int | 86861475 | Integrity and progress |
| `.sha256` | hex | `2c10788e...` | Integrity |
| `.credits[]` | `{asset, author, url?}` | | Attribution shown in the app |

Theme zip sizes: Retro 13.0 MB, Nature 11.6 MB, Retroflix 86.9 MB, Console Logos 4.0 MB. Each zip root holds `theme.json` and the asset folders. Retroflix's zip also includes its screenshots.

### 3.2 `theme.json` manifest, field by field (`schemaVersion: 1`)

| Field | Type | Seen in | Meaning |
|---|---|---|---|
| `schemaVersion` | int | all | 1 |
| `id`, `name`, `author`, `description`, `version` | | all | Same as index |
| `license` | string | console-logos | `"custom:<url>"` form |
| `derivedFrom[]` | URLs | console-logos | Upstream sources |
| `credits[]` | `{asset, author, url?}` | all | |
| `contains[]` | enum list | all | Same enum as the index |
| `settingsPreset` | object | retro, nature, retroflix | `{ "schema": 1, "global": { <setting>: <value>, ... } }`. Applied on install. The pre-theme settings can be restored later ("Themes → Customize"). Only `global` scope is seen; no per-platform scope in the public files. |
| `canvas` | map | retroflix | `primary`, `wall`, `wallGame` → paths to layout JSONs (section 3.4) |
| `wallpaper` | map | retroflix | `secondary` → image for the second screen (Retroflix's is 1240x1080, the AYN Thor bottom-screen size) |
| `backgrounds` | object | retro, nature, retroflix | `global` → one background for everything (Retro: an animated GIF); `platforms` → map from platform id to image, GIF, animated WebP or JPEG |
| `icons.platforms` | map | retro, retroflix | Platform card icons. Retro's collection "icons" are 1920x504 wordmark images rendered in the Splatink font, which is how that theme "sets labels in a font" without shipping a font. |
| `logos.platforms` | map | nature, retroflix, console-logos | Wordmark logos (transparent PNG, white) |
| `overlays.platforms` | map | retroflix | Section 2.3.1 |

The v0.6.0 notes also say theme packs can include **a font**. No public theme uses that, so its key name is unknown.

Asset specs seen in the wild:

| Theme / folder | Count | Format and size |
|---|---|---|
| Nature `backgrounds` | 22 | 21 GIF + 1 animated WebP, pixel art mostly 640x400 (up to 960x579), 7 to 24 frames, 1.2 to 2.4 s loops |
| Nature `logos` | 18 | RGBA PNG, up to 1920 wide |
| Retro `backgrounds` | 5 | GIF 500x500, 48 to 60 frames, about 1.8 to 1.9 s loops (`global` + 4 collections) |
| Retro `icons` | 28 | 24 platform icons 256x256 RGBA (device-shaped "folder" icons) + 4 collection wordmarks 1920x504 |
| Retroflix `backgrounds` | 78 | JPEG 1920x1080 |
| Retroflix `icons` | 78 | 1024x1024 |
| Retroflix `logos` | 79 | RGBA PNG, variable size |
| Retroflix `overlays` | 47 | 600x900 RGBA, about 95% transparent, ribbon badge in the top-right corner |
| Console Logos `logos` | 106 | RGBA PNG 1024 wide, white |

### 3.3 `settingsPreset.global`: every key seen (80 in Retroflix)

These names are the app's settings vocabulary. Values are as shipped. Meanings are inferred from the names and release notes.

**Platform browser (home)**
| Key | Values seen | Meaning |
|---|---|---|
| `enablePlatformBrowser` | true | Show the platform browser home screen, not a flat game list |
| `platformBrowserViewMode` | `Grid` | Grid or Slides (slides = one big card per platform) |
| `platformGridColumns` | 3, 4 | |
| `platformGridCardShape` | `Square`, `Landscape` (v0.6 adds tall 2:3) | |
| `platformGridOrientation` | `Horizontal` | Scroll axis (v0.6 "horizontal platform grid") |
| `platformCardShowBackground` | true/false | Draw the platform background inside the card |
| `platformCardForeground` | `Logo`, `Icon` (also Title, Hide) | What sits on the card |
| `platformSlidesForeground` | `Logo` | Same choice for Slides view |
| `platformGridAnimateActiveCard` | true/false | Animate the focused card (plays its GIF, may scale) |
| `platformGridAnimateAllBackgrounds` | false | "Run all background animations" (v0.4.1) |
| `platformGridShowCardOutline` | true | Focus outline |
| `showPlatformBackground` | true | |
| `showPlatformLastPlayed`, `showPlatformGamePreview`, `showPlatformGameCount`, `showPlatformRandomButton` | false | Slides-view widgets: last-played card, 5-cover fan, "N games", slot-machine random button |
| `platformBackgroundFallback` | `SystemWallpaper` | Also Waves, Floating Covers, Symbols, Symbols (Colorful), custom wallpaper, global platform background, none (v0.5.0) |

**Game views**
| Key | Values | Meaning |
|---|---|---|
| `gameViewMode` | `Grid` | Carousel, Grid or List; remembered per platform |
| `showGameCounter` | true | "49 / 81" |
| `titleOverflowMode` | `Scroll` | Scroll or wrap for long titles |
| `carouselVerticalAlignment` | `Top` | |
| `carouselHorizontalAlignment` | `Left` | The focused card can sit left, centre or right |
| `carouselReverseOrderWhenRightAligned` | false | |
| `carouselTitlePosition` | `Below` | |
| `carouselTitleAnchor` | `NearCover` | |
| `carouselHeightBudgetRatio` | 0.6456 | Share of screen height the carousel may use ("Carousel Height") |
| `carouselFocusScale` | 1.3567 | Focused card scale relative to neighbours ("Focus Scale"). Older demos show about 1.9 to 2.0. |
| `carouselNameDisplay` | `Logo` | Title text or game logo |
| `carouselTitleStyle` | `Plain` | "Text style" |
| `carouselBalancedLogo` | false | "Logo size" balancing (inferred) |
| `carouselMetadataFields` | `Description,Genre,ReleaseDate,Developer,Publisher` | Comma list |
| `carouselMetadataFirst` | false | "Content order" |
| `carouselShowAchievements` | true | RetroAchievements progress card |
| `carouselShowCardOutline` | true | |
| `carouselAnimateActiveCard` | false | The 3D tilt / active-card animation |
| `carouselTitleReadabilityShadingEnabled` / `...Strength` | true / `Strong` | Scrim behind the title |
| `gridCardSizeDp` | 90.46 | Continuous card size in dp |
| `gridTitleDisplay` | `Off` | "Focused game title" |
| `gridDetailPaneMode` | `Off` | Detail pane left, right or off |
| `gridPaneShowCover`, `gridPaneShowScreenshotVideo`, `gridPaneShowLogo` | | Layers of the detail pane |
| `gridMetadataFields`, `gridShowCardOutline`, `gridAnimateActiveCard` | | |
| `listCoverSide` | `Right` | |
| `listNameDisplay` | `Title` | Title or logo ("logo-wheel mode") |
| `listPaneWidth` | `Half` | |
| `listShowCoverArt`, `listShowScreenshotVideo`, `listShowLogo` | | Detail pane layers |
| `listMetadataFields`, `listShowCardOutline`, `listAnimateActiveCard` | | |
| `listTitleReadabilityShadingEnabled` / `...Strength` | | "Darken title area" |

**Look and backgrounds**
| Key | Values | Meaning |
|---|---|---|
| `appTheme` | `Oled` | Light/dark/OLED-black family |
| `appAccent` | `Blue` | Named accent colour |
| `accentStyle` | `Classic` | Probably the UI style switch, Classic (glass and blur) or Retro (scanlines, glow) (inferred) |
| `adaptChromeToBackground` | false | Adaptive chrome colours from the background ("adaptive light/dark interface") |
| `appFont` | `System` | Custom font picker |
| `retroCrtBarrel` | 0.0 | CRT barrel distortion strength |
| `backgroundStyle` | `PlatformBackground` | Primary-screen background source |
| `useScreenshotAsBackground`, `useFanartAsBackground`, `useVideoAsBackground` | true | Game media as background while browsing |
| `backgroundMediaPriority` | `video,fanart,screenshot` | Ordered fallback list |
| `backgroundBlurEnabled` / `backgroundBlurRadiusDp` | false / 3.0 | |
| `backgroundDimmingEnabled` / `backgroundDimmingAmount` | false / 0.25 | |
| `backgroundBlurTargets`, `backgroundDimmingTargets` | `platform_background,custom_wallpaper,system_wallpaper,fanart,screenshot,video` | Which background kinds the effects apply to |
| `secondaryBackgroundStyle` | `CustomWallpaper` | Second-screen background |
| `secondaryBackgroundUsesPrimary` | false | Mirror the primary |
| `secondaryUse{Screenshot,Fanart,Video}AsBackground`, `secondaryBackgroundMediaPriority` | | Same set for screen 2 |

Notably **absent** from presets: overlay settings (they live in the `overlays` block), sounds and music (a "Retro sound pack" exists as an app feature, not a theme asset), and per-platform view settings.

### 3.4 Canvas layout JSON (`schema: 4`)

Retroflix ships three layouts: `primary` (platform Slides view on the main screen), `wall` (the second-screen "Wall" at platform level) and `wallGame` (the Wall at game level). This is the v0.6.0 "free-placement editor" saved to disk. See `05_canvas_layout_schematic.png`.

```json
{
  "schema": 4,
  "elements": [
    { "kind": "logo",       "column": 0,  "row": 0,  "boxColumns": 26, "boxRows": 20, "align": "center" },
    { "kind": "covers",     "column": 30, "row": 13, "boxColumns": 18, "boxRows": 11, "align": "center" },
    { "kind": "lastPlayed", "column": 0,  "row": 20, "boxColumns": 27, "boxRows": 4,  "style": "transparent" }
  ],
  "shadow": { "edge": "start", "extent": 29, "strength": "strong" }
}
```

| Field | Meaning |
|---|---|
| `schema` | 4 (the format has already been revised 3 times) |
| `elements[].kind` | Seen: `logo`, `covers` (cover fan), `lastPlayed`, `gameLogo`, `details` (metadata block), `achievements`. The notes also list `icon`, platform name and shadow as placeable. |
| `column`, `row` | Top-left cell. Every layout fits exactly into a **48 x 24 cell grid**: max `column + boxColumns` = 48 and max `row + boxRows` = 24. (Inferred.) |
| `boxColumns`, `boxRows` | Element box size in cells |
| `align` | `center` seen; start and end presumably exist |
| `style` | `transparent` seen on `lastPlayed`, which drops the card's own backing |
| `shadow.edge` | `start` (left in LTR): a readability gradient from that edge |
| `shadow.extent` | Columns the gradient covers (29 or 25) |
| `shadow.strength` | `strong`, `medium` |

`wall-game.json` places `gameLogo` (0,1,23x11), `details` (0,13,26x11) and `achievements` (36,18,12x6) with a medium shadow of extent 25.

The Retroflix screenshots show the result. A Netflix-style platform slide has the big logo top-left with year and description text under it, a last-played chip at the bottom-left and a fanned stack of covers on the right. The game Wall has the game logo, the metadata block and an achievements card, all over full-bleed fanart darkened from the left.

### 3.5 Platform ids

Ids are short lowercase slugs, close to ES-DE system names but not identical (`gc`, `psx`, `genesis`, `master`, `tg16`, `wsc`). Pseudo-platforms: `all_collection`, `favorites_collection`, `recent_collection`, `collections_platform`. Full union (116): 3do, 3ds, all_collection, amiga, android, appleii, arcadia, arduboy, atari2600, atari5200, atari7800, atarist, atomiswave, bbcmicro, c64, cassette, cdi, channelf, coleco, collections_platform, cpc, cps1, cps2, cps3, doom, dos, dreamcast, ebook, favorites_collection, fbneo, fds, fmtowns, g7400, gamegear, gb, gba, gbc, gc, genesis, genesismsu, gw, intellivision, j2me, jaguar, jaguarcd, lynx, mame, master, megaduck, model3, moonlight, msx, n64, naomi, nds, ndsi, neogeo, neogeocd, nes, ngage, ngp, ngpc, odyssey2, oric, pc60, pc88, pc98, pcengine, pcfx, pet, pico, pico8, plus4, pokemini, ps2, ps3, psp, pspminis, psx, recent_collection, rpgmaker, satellaview, saturn, scummvm, sega32x, segacd, sg1000, snes, snesmsu1, steam, supercassette, supergrafx, supervision, switch, tg16, tgcd, tic80, triforce, vectrex, vic20, virtualboy, vita, wasm4, wii, wiiu, wiiware, windows, ws, wsc, x1, x68000, xbox, xbox360, xcloud, zx81, zxspectrum.

For our project: RomM identifies platforms by its own slugs (IGDB-derived), so an overlay or theme format keyed by platform needs an alias table. Supporting RetroHrai-style ids as aliases would make imports easy.

### 3.6 Theme UX (documented, v0.6.0)

Settings → Themes is a catalog with a details page per theme. You can install, update, retry failed downloads, and let downloads continue in the background. "Export your current look as a theme pack." Restore "before theme" settings under Themes → Customize. A theme can carry appearance and view settings, custom layouts, wallpapers, a font, backgrounds, icons, logos and overlays.

---

## 4. UI and animation

### 4.1 GIF facts

| GIF | Added | Size | Frames | Frame time | Length | Content |
|---|---|---|---|---|---|---|
| `UIDemo.gif` | 24 Dec 2025 (v0.3.0) | 800x451 | 114 | 70 ms (14.3 fps) | 7.98 s | Game carousel, PSP, 3D tilt on |
| `UIDemo0.4.0(1).gif` | 6 Mar 2026 (pre-v0.4.0) | 800x450 | 74 | 70 ms | 5.18 s | Platform browser grid, Nature theme |
| `UIDemo0.4.0(2).gif` | 6 Mar 2026 | 800x450 | 125 | 70 ms | 8.75 s | Game carousel with PSP UMD overlay and spinning cover |

All three are **idle loops**. Nobody navigates in them, so they show no screen transitions or scroll animations. Per-frame difference analysis confirmed this: no frame shows a large global change. The 70 ms sampling also could not resolve fast transitions anyway. Transition behaviour below comes from release notes, not frames.

### 4.2 Screen by screen

**A. Game carousel, v0.3 (`UIDemo.gif`, image 01 top-left, image 02)**
- Layout: a single horizontal row centred vertically. The focused cover is roughly 234x355 px on the 800x450 frame (about 52% of the screen height) and neighbours about 120x180, a **focus scale of about 1.95**. Neighbours are vertically centred on the focused card, with about 15 to 20 px gaps. Seven covers are visible and the outer ones are cut off by the screen edges. Neighbours are not dimmed or blurred.
- Focused card: rounded corners (about 10 px at this size) and a thin light outline (#B3AAC3-ish).
- **3D tilt**: the focused card wobbles continuously in perspective. Measured edge geometry shows its top width oscillating between 233 and 242 px (±2%) and the left edge leaning by ±4 px, on a cycle of roughly 5.5 to 6 s, smooth and sinusoidal-looking, mixing X and Y rotation. Estimated amplitude: a few degrees, about 3 to 6. The neighbours stay flat.
- Background: deep purple (#3C1A73 to #4F2193) with a dimmed platform image (a grey PSP shape) behind the top-centre and the carousel row.
- Top bar: `L1` key cap, platform pills (NDS NES PS2 **PSP** PSX SNES SWITCH WII WINDOWS), `R1`. The selected pill is filled lavender (#CFBCFC, almost exactly Material 3's dark-theme primary #D0BCFF) with dark text. Unselected pills are outlined with dim text and fade at the edges. Status on the right: wifi, a battery pill filled with the accent colour showing 96, clock 12:18. Typeface is a Roboto-like sans in caps.
- Bottom bar: back arrow and view-mode icon on the left, "48 / 80" counter in the centre, play icon, grid icon, `Y` hint and gear on the right. These are flat icons with no capsules.

**B. Platform browser grid, v0.4 (`UIDemo0.4.0(1).gif`, image 01 top-right)**
- A 4-column grid of rounded cards (about 180x175 px, about 10 px radius, about 12 px gaps). Row 1 holds the collections (all games, favorites, recent, collections), each with an icon and a lowercase label in a **monospace pixel-style font**. Row 2 holds platforms, each with a white wordmark logo (android, Nintendo 3DS, Nintendo DS, Nintendo Switch). A third row peeks under the action bar.
- Each card shows its platform's **animated pixel-art background**. Motion analysis: the focused card animates strongly (mean frame diff 4.15) while the others are nearly static (0.3 to 1.7). That matches `platformGridAnimateActiveCard`, with an opt-in "Run all background animations".
- Focus: a 2 px light lavender outline. No visible scale-up in this version.
- Page background: the focused card's background blown up to full screen (chunky pixels, dimmed), and it animates too. Later Play screenshots show it heavily blurred instead.
- Chrome: a floating status capsule top-right (wifi, battery, 19:37). Bottom-left capsules [screen-swap ⇄][grid], bottom-right [Y + grid][START][gear]. The capsules sit over the content as translucent dark "glass".

**C. Game carousel with disc overlay, v0.4 (`UIDemo0.4.0(2).gif`, images 01 bottom and 03)**
- PSP platform. The focused game sits in a **UMD shell overlay** about 358 px wide; neighbours are about 185 px (focus scale about 1.9). Neighbours also wear the UMD overlay but do not spin.
- **Spin**: the cover, masked to a circle, rotates **clockwise at a constant speed, one turn about every 8.6 to 8.75 s** (about 7 rpm, about 41°/s; the GIF loops on one full turn). The shell, the "PSP" and controller engravings and the centre "UMD" label stay fixed.
- Background: the platform's animated pixel-art aurora night sky (Nature theme's PSP background), full screen and moving.
- Top bar: `L2` / pills in a **monospace font** (PSP selected in lavender; PSX PS2 PSVita Windows WII GBA N64 NES SNES ...) / `R2`. Platform switching moved from L1/R1 to L2/R2 (buttons became configurable in v0.3.2).
- Bottom: three translucent capsules: [back ← | swap ⇄ | view-mode], [49 / 81], [Y | grid | START | gear].

**D. Google Play screenshots (later builds, 1600x900 device mockups)**
1. "Thousands of games. One launcher": an **All Games grid in a 5x2 arrangement**. Every game wears its own platform's overlay: 3DS cartridges with grey shells and white label strips, Switch cartridges with red tops, a PS1 game as a jewel case with a black spine, GameCube mini-discs, PS2 discs. Each object keeps its real proportions within uniform cells. The background is a dark green streaked texture, and a "1 / 3572" counter capsule sits at the bottom.
2. **Platform grid, Nature theme**, landscape cards in 4 columns with pixel-art backgrounds and logos. Collections use pixel-font wordmarks ("All Games", "Favorites", "Last Played", "Custom Collections"). The focused card has a **purple accent outline**. The page background is the focused card's art, heavily blurred. Action bar capsules include search, Y + grid, and "START + heart-controller logo".
3. **Grid with detail pane**: a big cover on the left, three columns of covers on the right, purple outline on the focused cover, blurred game fanart behind, platform pills at the top (PSP selected in purple with a glow).
4. **Carousel with title**: the focused cover is about 2x the neighbours, with a purple outline and glow. The game title "Patapon 2" sits centred below in a monospace font. Background: game fanart blurred, with a visible CRT/scanline texture (the Retro UI style).
5. **Slides view**: one large rounded panel (about 92% of the width, about 20 px radius) filled with the platform's art (an orange pixel sunset for PS2). The PlayStation 2 logo is centred, with "18 games • [L1] Random" in a pill and a **fan of 5 covers**: the centre one largest and frontmost, the side ones smaller, rotated outward and overlapping. The page background is a blurred version of the panel art.

**E. Theme screenshots (Themes repo)**
- Retroflix: Netflix-like. Pure black (OLED) chrome, full-bleed 16:9 platform art, a big logo top-left, year and blurb, a cover fan bottom-right, a "Play" pill, red corner ribbons on every cover, and a grid of square platform-icon cards (a separate panel in the screenshot, probably the second screen).
- Retro: platform "icons" are photoreal controller and handheld squircles (256 px), with collection labels in a brush-script wordmark over a noisy green animated backdrop.
- Nature: landscape pixel-art cards with logos.

**F. "Overlays Guide" video thumbnail (v0.3.2)**
- Carousel of PSP UMDs over the focused game's fanart, which is enlarged and blurred. Below: title, then a **metadata row with icons**: genre ("Racing, Arcade"), date ("2005-11-15"), developer ("<> Team Fusion"), publisher ("Electronic Arts"). Other frames show the **Floating Covers** background: many small covers scattered at random tilts on a dark field.

### 4.3 Animation catalogue

| Animation | Evidence | Timing / behaviour |
|---|---|---|
| Focused card 3D tilt ("3D card animations", optional) | Observed (GIF A) | Continuous slow wobble, about 5.5 to 6 s cycle, a few degrees, focused card only |
| Disc cover spin ("Spin cover art") | Observed (GIF C) | Linear, clockwise, about 8.7 s per revolution, focused card only |
| Animated backgrounds (GIF/WebP/MP4) | Observed (GIFs B, C); theme assets | Pixel-art loops of 1.2 to 2.4 s; by default only the focused card animates; "Animated backgrounds pause when idle" (v0.4.0) |
| Focus scale | Observed | About 1.9 to 2.0x in the default carousel; configurable "Focus Scale" in v0.6 (Retroflix uses 1.36) |
| Dynamic background swap to the focused game's fanart, screenshot or video | Documented and observed | Video, then fanart, then screenshot priority; blur and dim configurable per target; "Smoother Background Transitions" (v0.3.2) |
| Launch animation | Documented | The cartridge spins and slides into a virtual slot; v0.6 adds a CD-disc variant and Off; optional platform intro video afterwards (skip with A/B) |
| Game and Platform Options dialogs | Documented | 3D card-flip open (v0.4.0, refined v0.6.0) |
| Slides-view platform switch | Documented | "Subtle animation" (v0.6.0) |
| Wall view (second screen) | Documented | Slides in the browsing direction |
| Action bar | Documented | Animates between views |
| Random game | Documented | Slot-machine reel with sound and haptics (v0.4.2) |
| Screen swap (dual screen) | Documented | Slide, Fold, Dissolve or Off (v0.5.1) |
| Dropdowns | Documented | Smooth open/close (v0.5.1) |

For reference only: the developer's website animates its demo cards with `transform 700ms cubic-bezier(0.22, 1, 0.36, 1)` and spins its disc demo at 40 s per turn. That is website CSS, not the app.

### 4.4 Typography and colour

- Fonts: early builds used a Roboto-like sans in caps for chrome. From v0.4 the demos use a **monospace, slightly pixel-flavoured font** for pills, counters and labels; this is the user-selectable "Custom font" (v0.4.0). Themes can bundle a font (v0.6.0). Retroflix sets `appFont: System`.
- Colour: the UI looks like Jetpack Compose Material 3. The selected pill #CFBCFC is close to the M3 baseline primary #D0BCFF, and accent-tinted battery and outline follow it. Later builds use a saturated purple accent (#732AFA-ish) for outlines with a soft glow. `appTheme` offers an OLED-black option; `appAccent` takes named colours such as Blue.
- Two UI styles since v0.5.0. **Classic**: translucent "glass" capsules with live blur. **Retro**: scanlines, glow, restyled buttons, optional CRT barrel distortion. "Reduce Blur Effects" turns off the blur layer, and on Android below API 32 the app renders without blur.
- Shapes: everything rounded. Cards have about 8 to 12 px radius at 800 px width and scale with card size (v0.4.2). Pills and capsules are fully rounded. Readability scrims (gradient "shadow" from a screen edge, "Darken title area", title shading strength) are first-class settings.

---

## 5. Feature list, grouped, with notes for our project

**Library and organisation**
- Unified library across emulators; setup wizard scans folders; multi-root ROM setup.
- Custom platforms using any Android app as the emulator, with custom extensions and launch methods.
- Collections (custom, Favorites, Recently Played) as pseudo-platforms; collection ordering; favorites-first sort.
- Multi-disc M3U with individual discs hidden; hidden games.
- Global search overlay (v0.5.1); search and filtering on the roadmap.
- *For us*: RomM already provides platforms, collections, favourites and multi-file games. The pseudo-platform trick (collections as platform cards with their own background, icon and logo) is worth copying as a concept.

**Views**
- Carousel, Grid, List, each with many layout options; per-platform view memory.
- Platform browser in Grid or Slides; second-screen Wall view.
- Free-placement canvas editor (48x24 grid) for slides and Wall layouts.
- Detail panes with layered cover, screenshot or video, and logo.
- *For us*: the canvas grid is a simple, theme-exportable layout model and a good fit for a Rust UI.

**Visual**
- Card overlays (section 2), 3D tilt, spin, focus scale, outlines.
- Dynamic backgrounds from fanart, screenshots and video, with blur and dim per target; animated GIF, WebP and MP4 backgrounds; procedural fallbacks (Waves, Floating Covers, Symbols); Wallpaper Engine and system wallpaper.
- Custom fonts; Classic and Retro UI styles; CRT barrel; accent and OLED themes.
- Launch animations (cartridge, CD-disc), platform intro videos.

**Dual screen** (a big differentiator on AYN Thor and similar devices)
- Widget Board (1 to 4 auto-arranged slots: Now Playing, System Stats, Recently Played, achievements, any Android app widget); Screen Mirror widget with zoom, trackpad and freeze-frame; Wall view; independent wallpapers; per-platform and per-game display preference; virtual second screen on single-screen devices; swap animations.
- *For us*: on Windows this maps to multi-monitor; on Android, to `Presentation`/secondary displays. Decide whether it is in v1.

**Metadata and scraping**
- IGDB, TheGamesDB, ScreenScraper (with login), SteamGridDB (API key); background batch scraping; multi-provider media picker; preferred cover format (Covers, 3D boxes, Physical media, Mixes); gameplay videos; platform media scraping; manual metadata editing; media migration from other frontends.
- *For us*: RomM is the scraper. RomM can already store ScreenScraper `box2d`, `box3d`, `physical`, `miximage`, `logo`, `fanart`, `video`, `bezel` and more. A per-platform cover-type preference (for example `physical` for disc platforms so spin looks right) is cheap to add on our side.

**Platforms and launching**
- Wide emulator support; per-game emulator override; Windows games via Winlator, GameNative and GameHub shortcuts; Android apps (icon fallback).

**Controls and audio**
- Hardware button mapping through an Accessibility service (hotkeys for volume and brightness); configurable navigation buttons; haptics.
- Browsing music, per-platform and per-game tracks with crossfade; looping toggle; UI sound packs (Retro pack); UI sounds volume.

**Data**
- Backup and restore; theme export; network transfer (v0.6.0); RetroAchievements progress cards.

---

## 6. Takeaways for an original design (not a copy)

1. **Separate the frame art from the geometry.** RetroHrai's quality comes from photoreal frame PNGs plus a mask. An original system could describe the window and mask geometry declaratively (a rounded rect, a circle with a hole, a polygon, or a mask image) and keep frame art optional. Our own built-in presets could then be drawn procedurally or vector-based, which avoids licensing problems and scales to any resolution.
2. **Pin the card box to the frame**, not to the cover, as issue #79 asks. Cover fit modes (crop, letterbox, stretch, preserve) apply inside the window. Outline and shadow use the frame's silhouette (issue #83).
3. **Make motion data, not code**: spin (speed, direction), wobble (amplitude, period), focus scale and launch style, settable per overlay preset and per game.
4. **Theme format**: a manifest close in spirit (id, version, contains, credits, sha256-verified zip, settings preset, layouts on a cell grid, per-platform asset maps) keeps us compatible with the ecosystem's expectations. Use our own key names and add a platform-alias table for RomM slugs.
5. **Two-tier catalog** (catalog → repos → index) for third-party theme repos is a good idea to keep.

---

## 7. Questions for the user

1. **Overlay scope**: only card overlays around covers (cartridge, disc, case), or also in-game bezels and device frames? RomM can serve `bezel` media.
2. **How deep should the editor go?** RetroHrai's public surface is frame PNG + mask + aspect, fit, fill + spin, as named presets. Do you want more: multiple layers, offsets and anchors, procedural gloss and reflections, drop shadows, text slots (auto-printed title or product code on the label), tint per game?
3. **Art source**: draw our own original preset art (vector or procedural), rely on community packs, or both? RetroHrai's built-ins are third-party art we cannot reuse.
4. **Compatibility**: should we import RetroHrai-format themes (`theme.json` + zip) so users can bring Retroflix, Nature and similar packs, subject to each pack's licence? Or use a clean format only?
5. **Where per-game choices live**: overlay and cover overrides stored locally per device, or synced through RomM (user notes or props) so they follow the user across Windows and Android?
6. **Motion budget**: are 3D tilt, disc spin, animated or video backgrounds and launch animations day-one features, given low-end Android handhelds?
7. **Which views ship first**: carousel, grid, list, platform slides, second-screen Wall? Do you want the free-placement canvas editor?
8. **Dual screen and multi-monitor**: in scope for v1 (AYN Thor and similar), or later?
9. **Cover type per platform**: should we default disc platforms to RomM `physical` media (disc scans) and cartridge platforms to `box2d`, so overlays look right without user effort?
10. **UI styles**: do you want a "Retro" style (scanlines, CRT barrel, pixel font, sound pack) as well as a clean style?

---

## 8. Sources

- Release repo: https://github.com/retrohrai/Releases (README, catalog.json history, assets/*.gif)
- Themes repo: https://github.com/retrohrai/Themes (repo-index.json, */theme.json, retroflix/canvas/*.json)
- Release notes read via WebFetch: https://github.com/retrohrai/Releases/releases (pages 1 to 3), tags v0.3.2, v0.4.1, v0.6.0-alpha01, v0.6.0
- Issues: https://github.com/retrohrai/Releases/issues/78, /79, /83
- Google Play: https://play.google.com/store/apps/details?id=com.retrohrai.launcher
- Website: https://retrohrai.app (landing page JS bundle, `/media/platforms/*` overlay and mask samples, `/manuals`)
- Interview: https://gardinerbryant.com/just-play-the-story-behind-retrohrai/
- YouTube channel https://www.youtube.com/@RetroHrai: "RetroHrai! v0.3.2 - Overlays Guide" (eGQ2Bmj0PJM), "RetroHrai! v0.6.0 - Themes Come True!" (pIoQ9zlKJmw), plus v0.2.0 to v0.5.1 review videos (titles via oEmbed, thumbnails only)
