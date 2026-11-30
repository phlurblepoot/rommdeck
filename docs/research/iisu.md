# iiSU: home screen, visual language, theming, onboarding, RomM and data model

Research for a new Rust emulation frontend (Windows and Android first) built around a RomM library, with a home screen comparable to iiSU's but original.

- **Subject:** iiSU ("The visuals-first emulation frontend"), Android-first and closed source, Alpha 0.0.7.5 (released 2026-11-08).
- **Sources:**
  - The public repo `iisu-network/iiSU`: README, `updates/catalog.json`, demo PNGs and logo.
  - The website: https://iisu.network, including /faq, /news (12 posts and the RSS feed), /gallery and /wiki.
  - The 0.0.7.5 APK and the `starter-v1.2.0` starter pack, inspected at the surface only: archive listings, native library names, the manifest, and non-code assets. No dex or native code was decompiled or disassembled.
- **Date of research:** 2026-11-30.

Reference images are in `images/iisu/`. They are for your reference only and must not be shipped.

| # | File | What it shows |
|---|------|---------------|
| 1 | [01_single_screen_home_grid.png](images/iisu/01_single_screen_home_grid.png) | Real alpha, single-screen Home in Standard grid mode: a glass panel over the game's background art |
| 2 | [02_dual_screen_home_dark.jpg](images/iisu/02_dual_screen_home_dark.jpg) | Real alpha, dual-screen (DS-style) Home in dark mode: platform title card on top, grid and nav bar on the bottom |
| 3 | [03_concept_dual_home_and_platforms_light.jpg](images/iisu/03_concept_dual_home_and_platforms_light.jpg) | Official concept: dual-screen Home and Platforms in light mode |
| 4 | [04_concept_games_quickmenu_achievements.jpg](images/iisu/04_concept_games_quickmenu_achievements.jpg) | Concept: game list with an expanded focus card, the Quick Settings overlay, and the achievements view |
| 5 | [05_concept_single_wiisu_xmb_ra.jpg](images/iisu/05_concept_single_wiisu_xmb_ra.jpg) | Concept: single-screen WiiSU Home (mixed-size tiles), XMB platforms, XMB games, RetroAchievements page |
| 6 | [06_alpha_0.0.7_wiisu_widgets_and_ds.jpg](images/iisu/06_alpha_0.0.7_wiisu_widgets_and_ds.jpg) | 0.0.7 launch art: WiiSU Home with widgets (single screen) next to the DS layout |
| 7 | [07_xmb_platforms_and_context_menu.jpg](images/iisu/07_xmb_platforms_and_context_menu.jpg) | Real alpha XMB platform view (Switch, 259 games), photo of a DS device, and the 0.0.7.4 game context menu ("Manage Media") |
| 8 | [08_default_background_videos_contact_sheet.jpg](images/iisu/08_default_background_videos_contact_sheet.jpg) | Contact sheet of the 8 bundled 15 s animated backgrounds (4 frames each) |

---

## 1. Product summary

- **What it is.** iiSU is an Android launcher and frontend that can replace the device's home app (it registers the `HOME` and `SECONDARY_HOME` intents).
- **Who it targets.** Handhelds such as the AYN Odin 2 and Thor, Retroid Pocket 5, AYANEO Pocket DS, Anbernic and OneXSugar. Development leans towards dual-screen devices.
- **Language.** The FAQ says it is written in Kotlin.
- **Business model.** It is free with no Pro licence and funded through Ko-fi and Patreon. The Android app will stay closed source. A desktop client is planned on a different codebase, and the web component library "MizuUI" is to be open-sourced.
- **Ecosystem.**
  - **iiSU Network accounts** (`accounts.iisu.network`): friends, chat and online services, all optional.
  - **iiDB** (`iidb.iisu.network`): a curated, community-submitted asset and metadata database of about 130k games, about 300 platforms and over 1M hashes, seeded from the Libretro DB.
  - **iiDB public API** (`https://iidb-api.iisu.network/api/v1`): uses an `X-API-Key` header and batches up to 25 games per request. Catalog metadata is CC BY-SA 4.0; artwork is **not** covered by that licence.
  - **"Shopii"**: a planned store or hub for themes, icon packs and sounds.
- **Integrations.**
  - RetroAchievements: hashing through the native rcheevos library, plus a full RA tab and widgets.
  - Discord: friends, DMs and rich presence through the Discord Social SDK.
  - ES-DE: metadata and media linking without duplicating files.
  - Scrapers: ScreenScraper, SteamGridDB, TheGamesDB and iiDB. IGDB was removed in 0.0.7.4.
  - RomM: marked experimental (see §5).

**Note for your project:** iiDB's API is now open to third-party frontends under its terms. Its asset taxonomy is a useful model even if you never call it: 1:1 *icon*, 1:1 *boxart*, *iiSU boxart* (pre-bordered), 16:9 *banner*, about 3:1 *hero*, *logo*, *screenshot*, and *soundbite* (at most 10 s and 5 MB). Its data model splits *parent* (artwork shared across releases) from *game* (an individual release).

---

## 2. Home screen: layout and navigation

### 2.1 Global frame (the same on every page)

The chrome is a thin HUD around a large content panel. Reading the single-screen demo from top to bottom:

```
┌──────────────────────────────────────────────────────────────────────┐
│ [+1 (o)(o)(o)]LT    ( Animal Crossing New Leaf )    RT[🔔¹ 05:22 | 03/15 | 100% ▭] (avatar) │  ← top HUD
│ ┌──────────────────────────────────────────────────────────────────┐ │
│ │  [■][■][■][■][■][■][■][■]                                         │ │
│ │  [■][■][■][■][■][■][■][■]      content panel (glass, rounded)    │ │
│ │  [■][■][■][■][■][■][■][■]                                         │ │
│ └──────────────────────────────────────────────────────────────────┘ │
│ [Ⓑ Back  ⊖ Details]   LB[ 🏠  🎮  🏆  🙂  ⣿ ]RB   [Ⓐ Select ⊕ Menu]       │  ← bottom HUD
│                            ───── (active tab underline)                │
└──────────────────────────────────────────────────────────────────────┘
```

- **Top left: social cluster.** Overlapping circular friend avatars with a "+N" count ("0 online" when nobody is online), tagged with an **LT** key badge. LT opens the friends and notifications side. The concept shows "+ 4 more" with four avatars.
- **Top centre: title pill.** Shows the focused item's name (for example "Animal Crossing New Leaf"), "RetroAchievements" on that tab, or the current folder.
- **Top right: status pill.** Holds a notification bell with a count badge, then `time | MM/DD | battery% + battery glyph`, tagged **RT**, and a circular **profile avatar** at the far right.
- **Bottom left: hint card.** `Ⓑ Back`, `⊖ Details`. On Home it shows `Ⓨ Edit` instead.
- **Bottom centre: nav bar.** A pill-shaped dock with LB and RB key badges at its corners. The tabs are:
  1. **Home**: a house glyph in a purple-to-blue gradient.
  2. **Platforms / Games**: a cyan controller.
  3. **RetroAchievements**: a yellow trophy.
  4. **Friends / Online**: a teal smiley in a rounded square.
  5. **Apps**: a red 3×3 dot grid, which opens the app drawer.

  The concept adds a **Shopii** bag icon and splits it into a second cluster with the avatar. A short horizontal bar under the dock marks the active tab. The nav bar can be pinned per page (Home, Apps, Platforms, Games, RA). When it is hidden, a touch target remains at the bottom centre.
- **Bottom right: hint card.** `Ⓐ Select`, `⊕ Menu`.
- **Key badges.** Small white rounded squares with dark text (LT, RT, LB, RB) sit on the corners of the pill they control, a nice affordance for controller users. Face-button hints use circled glyphs (Ⓐ Ⓑ ⊖ ⊕ Ⓧ Ⓨ). The **A/B and X/Y swap** for Nintendo layouts is a setting.
- **Controller map.**
  - **LB/RB:** switch tabs.
  - **LT/RT:** open the side panels.
  - **A:** select.
  - **B:** back. On a top-level page, B opens the **app drawer**.
  - **Select (−):** "Details" and the Quick Settings context menu.
  - **Start (+):** global Menu.
  - **Y:** swap screens on DS devices, or Edit on Home.
  - **X / Y:** achievements and media shortcuts on a game.
  - **L + R:** **Global Search** across ROMs, consoles, apps, collections, folders and categories.
  - **Right stick:** quick navigation.

### 2.2 Single-screen mode

See images 1, 5 and 6.

- **Standard (grid) Home.** A rounded glass panel fills most of the screen and holds a uniform grid of square tiles (8 columns × 3 rows on a 16:9 handheld). Behind it is the focused item's background art, blurred and dimmed under a scrim with adjustable opacity. "Standard" scrolls horizontally: the onboarding preview shows the next column peeking at the right edge.
- **WiiSU Home** (0.0.7).
  - **Pages.** Horizontal pages with **peeking neighbours**, `◀ ▶` arrows and page dots, in the spirit of the Wii U menu.
  - **Tile sizes.** Tiles come in mixed sizes: 1×1 icons, a 2×1 "Jump back in!" tile, a 2×1 "Been a while…" tile, and 2×2 and 3×1 art tiles.
  - **Widgets.** Achievements summary, Playtime activity, Image/GIF, Web (HTML), native Android widgets, Calendar, Clock, Recent achievement, Active tasks, Library, Hero and others.
  - **Layout editing.** Tiles are user-resizable. Users can reorder with undo, keep persistent empty slots and use "fill gaps". Layout snapshots can be saved, imported and exported, and the top and bottom screens can have different layouts.
- **XMB mode** (0.0.6; image 7 and concept image 5).
  - **Platform column.** A **vertical** column of platform tiles sits left of centre, with the focused tile scaled up (about 2×) and given a coloured gradient border.
  - **Parent indicator.** To its left is the parent category icon (the controller for "Platforms") with a `←` arrow showing the horizontal axis.
  - **Text block.** To the right of the focused tile: a large title (for example "Nintendo Switch") and a dark pill badge ("Total Games: 259"; in the Games view, "Playtime: 3 hours").
  - **Corner cards.** In the Games view, a gameplay *Media* card (Ⓧ Media) and an *Achievements* chip (🏆 4/101, Ⓨ) sit at the bottom right.
  - **Background.** The background reacts to the focused game.
  - **Polish.** A drop shadow was added in 0.0.6.2.
- **Carousel mode** (0.0.7.4). XMB turned horizontal, scrolling games with wider art previews.
- **Layout picker names** (from resource keys): `standard`, `horizontal_xmb` (Carousel) and `vertical_xmb`, each with light and dark preview art. The ROM browser also has a `grid` / `list` mode.

### 2.3 Dual-screen mode (AYN Thor, AYANEO Pocket DS, and similar)

See images 2, 3 and 6.

- **Top (primary or "showcase") screen.** It is mostly media and has almost no chrome: only the top HUD pills and a bottom-right hint strip (`Ⓐ Select Ⓑ Back ⊖ Details ⊕ Menu`). What it shows depends on focus:
  - **A platform:** a big **platform title card**. This is a rounded "CRT-glass" panel (about 1.74:1) with an inner bevel and glow, a grid or scan-line texture, and the platform logo. See the GameCube and PSP cards in images 2 and 3.
  - **A game:** a full-bleed hero or background with the **title logo** composited on top, sometimes inside an oval vignette (0.0.7). Bottom-left is a gameplay *Media* thumbnail card (Ⓧ Media); bottom-right is an *Achievements* card (🏆 13/151, Ⓨ).
  - **An achievement:** a detail card with icon, title, date, description, a Hardcore badge, points, unlock-rate bar and friends' avatars (concept).
- **Bottom (secondary, touch) screen.** The nav bar sits at the top (with the avatar at the far right), and below it is a rounded panel holding a 4-column grid. The first row of Home has a **2×1 "Jump back in!" tile**: the last game's background art with its box art inset and an `Ⓐ Jump back in!` pill. Then come platform tiles, collections and games.
- **Screen roles.**
  - Users can swap screens (press **Y**), and the swap animates with a "domino" effect.
  - Each game can launch on the top or bottom screen; context-menu keys include `launch_top`, `launch_bottom`, `launch_internal` and `launch_external`.
  - While a game runs on one screen, iiSU stays alive on the other. A special-use foreground service keeps the dual-display restore state. In the Persona 5 screenshot the game runs on top while the Home grid stays usable below.
  - Planned uses for the free screen include achievement tracking, media controls, DMs and wikis.
  - Per-screen icon sizing and per-element enable/disable are settings. A detection prompt appears when a second display connects.
- **Android integration.** `SecondaryHomeActivity` handles `android.intent.category.SECONDARY_HOME`, so iiSU is the launcher on the second display too.

### 2.4 Pages / tabs

- **Home.**
  - **Contents:** a user-curated mix of games, platforms (consoles), collections, apps, folders and widgets, plus "Jump back in".
  - **Adding items:** select an item anywhere, open Quick Settings (Select), and choose "Add to home page".
- **Platforms → Games.**
  - The Platforms tab is a grid or XMB of platform tiles plus a large `+` "Add Console" tile. Entering a platform shows its games.
  - Platform tiles are square with the platform glyph in its brand colour over a faint line-art illustration (see §3.4).
  - Entering and exiting a console uses a "domino-style" staggered animation.
- **RetroAchievements.**
  - **Header:** a profile chip with points, then tabs *By Platform / Recently Earned / Completion* and a grid/list toggle.
  - **Rows:** each is a card with the game icon, title, recent badge strip, progress bar and `64/93 🏆`. Mastered games get a crown icon and a yellow bar.
  - **Footer:** a platform filter strip of small platform icons.
- **Friends / Online.** Discord friends tiles, DMs with media previews, and presence.
- **Apps.** Android apps in a grid, a drawer popup with recents (0.0.7.4), and Android games mixed into the ROM surfaces.
- **Collections.**
  - Users create collections with custom art and system sorting, add ROMs through Quick Settings → "Add to Collection", and can rename them.
  - 0.0.7.5 adds **autofill from iiDB** with an automatic collection icon.
  - RomM collection sync is supported.
  - Collections open as a focused popup.

### 2.5 Quick Settings (Select) and context menus

Select opens a **context-sensitive** menu. 0.0.7.4 reorganised these into Game, App, Console, Platform and Home groups. In the real UI (image 7) it is a dark glass sheet over a dimmed dot-grid backdrop:

- **Header:** the item name with a ✎ pencil (custom name).
- **Hero row:** **"Manage Media"**, a large card with an icon and the game's art bleeding in from the right.
- **List rows:** each has an icon, a primary label and the item name as a subtitle: *Settings*, *RetroAchievements*, *Add to home*, *Add to Collection*, and more.

The concept (image 4) shows the Home or system variant:

- **List column:** *Edit Home ✎* (highlighted), *WiFi/BT Settings*, *Refresh Metadata*, *Switch Mode*, *Power Off*.
- **Icon column on the right:** media, music, folder, power-plug and gear buttons.
- **Now-playing card underneath:** cover, title, artist and a progress bar for the home music player.

Action vocabulary found in the UI string keys (useful as a feature checklist):

- **Launch:** launch top/bottom/internal/external, always launch with, choose screen.
- **Emulator:** change emulator, choose core, Console Settings → Edit Console Settings.
- **Visibility and naming:** hide ROM or app, custom name.
- **Media:** manage media, with slots for icon, title, background, gameplay, box, screenshot, soundbite and home icon. Actions are scrape, search, fill missing, overwrite, pin, preview, primary/secondary.
- **Borders and style:** dynamic borders, glass, icon style, home design.
- **Home:** edit home, refresh home, pin navigation, add or remove from home.
- **Collections:** add to or remove from collection.
- **Data:** refresh metadata, refresh RetroAchievements, generate a PS Vita file, rescan console.
- **RomM:** download or delete a RomM ROM, download or delete all, get RomM RA data.
- **System:** open Wi-Fi or Bluetooth settings, sleep, restart, shutdown, power off, sign out, reload themes, enable or disable theme.

---

## 3. Visual language

### 3.1 Overall style

The look is soft, toy-like, glossy, rounded and pastel: a modern take on Wii, Wii U and 3DS menus mixed with PSP XMB motifs. There are **two first-class modes**:

- **Light (the concept default).** A near-white background (`#F2F2F2`) with a **fine dot-grid texture**, pastel platform colours, white tiles with thin coloured gradient strokes, and dark warm-grey text (about `#4C4552`).
- **Dark.**
  - **Panels:** deep indigo or eggplant (`#393459` for the grid panel, `#3A3D53` for the HUD pills).
  - **Backgrounds:** navy (`#0F1328` to `#1B2140`) with the same dot grid.
  - **Text:** white.

### 3.2 Colour

- **Brand gradient** (logo SVG): `#3700DA` → `#8258FA` / `#5E84FF` / `#C56EFF` → `#FF00BF`, with cyan accents `#00C8FF`, `#68CCFF`, `#71E0FF`. The web `theme-color` and README badge use `#7C3AED` (violet-600).
- **Focus ring.** A 3–4 px **multi-stop gradient stroke** around the focused tile running cyan `#3AD4FA` → blue `#5397F6` → violet `#7A58ED` / `#8265E5`, with a soft outer glow and a slight scale-up. 0.0.6 introduced a "new focus ring with smoother gradient". The selection gradient colours are user-customisable per light and dark mode (0.0.7.4).
- **Platform colours.** Each platform has a signature colour used for its tile stroke, glyph and dynamic border: SNES magenta to lavender, Switch red, PSP violet, DS pink to cyan, GameCube indigo, PlayStation lavender, Android and "apps" mint green.
- **Nav-bar icons.** These are the most saturated elements: a purple-to-cyan house, a cyan controller, a yellow trophy, a teal smiley and a red dot grid. They are chunky with a 3D bevel and a white rim (the bundled `res` art includes a 3D house icon).

### 3.3 Shape, surfaces, glass

- **Corner radii.** Game tiles are squares with small radii. The border pack declares `roundRadiusPct: 6.25`, about 6% of the tile side. Panels and the nav bar use much larger radii (pills, or 24–32 px), and HUD elements are full pills.
- **Tile treatment.** Each tile has a **thin light rim** (white in light mode, about `#B0ADD2` in dark) and a soft drop shadow. There is no title text by default ("Show ROM titles" and "Show app titles" are onboarding toggles), so the art carries the meaning.
- **Glass.**
  - **Surfaces:** "Glass Effect for certain UI elements" (0.0.6), "glass-style context menu buttons, surface primitives" (0.0.7), "glass haze" (0.0.6.2) and a "glass outline" toggle.
  - **Real UI:** the single-screen grid panel is a translucent frosted rectangle over the blurred background art, with a 1 px light outline.
  - **Overlays:** context sheets are dark translucent panels over a dimmed, dot-patterned scrim.
- **Dot-grid texture.** A subtle regular dot pattern appears on backgrounds, scrims and title cards. It is a recurring signature.
- **Platform title cards.** A rounded rectangle with a bulged "CRT glass" look: inner white rim, vignette and grid lines.
- **Neumorphic placeholders.** Bundled UI art includes soft white tiles with grey folder or controller glyphs (empty and placeholder states), a grey "?" tile (unknown) and a slanted two-step tab shape (a Wii-style banner bar).

### 3.4 Platform icon style (starter pack and iiDB guidelines)

- **Format:** 512×512 squares (1024 recommended for iiDB) with about 6% corner radius.
- **Stroke:** a 2–3 px gradient stroke in the platform colours.
- **Background:** a **faint, desaturated line-art illustration** of the platform's mascots (Mario and Yoshi for SNES, Pokémon for DS, Kirby for Switch), plus a light halftone and dot texture.
- **Glyph:** a **bold, flat platform symbol** centred in the platform colour, often with a 2-colour gradient.
- **Dark variant** (`dark_<id>`): the same composition over a dark-tinted illustration.
- **Game "iiSU box art":** square art plus a platform border with a coloured platform badge in the **top-left corner**. The client now applies this automatically as "Dynamic Borders" (§4.3).

### 3.5 Typography

Fonts bundled in the APK (identified from font name tables):

- **Cal Sans:** the default since 0.0.7. A geometric display sans, also used on the website.
- **Console Sans** (by PuzzylPiece): Regular, Medium, Semibold, Bold and Extrabold. A rounded, slightly squarish "game UI" sans, visible in the demos' HUD and hint text.
- **Gamemaster** and **Gamenum:** a stylised display face and a numeric face.
- **Arctainium:** a display face.
- **Roboto Medium:** a small subset.
- The website uses Cal Sans with DM Sans for body text.
- **Usage pattern:** bold or semibold everywhere. HUD text is about 14–16 sp, titles 28–40 sp, and hints use the circled button glyphs. A font picker with weights was added in 0.0.7.

### 3.6 Iconography

- **Nav and system:** chunky, filled, multi-colour icons with a 3D bevel.
- **Menu rows:** thin monochrome line icons (sliders, medal, house, folder).
- **Platform glyphs:** flat, bold and single-colour.
- **Indicators:**
  - **Badges:** a small platform badge at the top-left of game tiles, and an RA trophy marker.
  - **Loading:** a loading spinner at the top-left during hashing, and ES-DE loading overlays.
  - **Status:** a "not downloaded" indicator for RomM entries and hidden-item hints.

### 3.7 Sound and haptics (part of the identity)

- **Bundled UI sounds:** `Navigation`, `Menu Navigate`, `Open`, `Close`, `Open ContextMenu`, `Open App`, `Open Rom`, `Open AppRom`, `Enter ConsolesApps`, `Exit ConsolesApps`, `Friends Tab` and `Key Click`.
- **Domino sounds:** `domino_icons_{1,2,0_5,6_11,12_plus}.ogg`. The *domino* cascade sound is chosen by how many icons animate in.
- **Home music:** 8 bundled tracks (`aero`, `aero_calm`, `iichannel`, `network`, `overture`, `iisu_main`, `onboarding`, `home_theme`), about 15.6 MB of OGG. Users can import custom music, shuffle, and schedule time-of-day tracks.
- **Soundbites:** per-game clips of at most 10 s that play when the user hovers a ROM after a delay, handing off from the home music.
- **Haptics:** feedback levels that follow real focus movement.

---

## 4. Motion and animation

### 4.1 What could be measured

No public video of the live UI was reachable from this machine. The website has no embedded video, and YouTube downloads were not attempted. Frames were extracted from the **8 bundled background videos** (APK `res/*.mp4`) into `scratchpad/frames/iisu/` (image 8).

- **Format.** Each is 1920×1080 or 1920×1066, 30 fps, **15.0 s (450 frames)**, silent, H.264 or HEVC, made as a seamless loop.
- **Content.** A field of about 20 **extruded 3D platform glyphs** (Wii U pad, Switch, Android, DS, GameCube, PS, Dreamcast swirl, Vita "V", N64 and others) floating on a navy or white dot-grid background.
- **Motion.** Each glyph slowly **sways or rocks in place** (yaw about ±20–30°, slight pitch) with eased, pendulum-like motion and almost no translation. One full cycle per 15 s loop, phase-offset per glyph.
- **Four variants:**
  1. Colourful on dark navy.
  2. Colourful on white.
  3. Muted on dark (glyphs at about 15% opacity, for low distraction).
  4. Muted on white or pale blue (ghosted grey glyphs).

### 4.2 Motion vocabulary from release notes

These are qualitative; the timing figures are my design estimates, not measurements.

| Motion | Source | Description / suggested timing |
|---|---|---|
| **Domino animation** | 0.0.7, 0.0.7.4 | Tiles cascade in or out with a per-item stagger when entering or exiting a console, swapping screens, and moving through XMB and grid views. Sound varies with item count. *Estimate: 20–40 ms stagger per tile, 180–250 ms per tile with ease-out and a slight overshoot.* |
| **Focus move** | 0.0.6–0.0.7 | Gradient ring plus a scale-up (about 1.05–1.1× in grids, about 2× in XMB) with a glow. Focus "follows real movement" with sound and haptics. *About 120–160 ms.* |
| **Background crossfade** | 0.0.6, 0.0.7.4 | Background art crossfades to the focused item. "Cinematic browsing" adds animated **title-art movement** (slow drift or zoom) in XMB. *Crossfade about 300–500 ms; drift is continuous.* |
| **Title Swivel** | 0.0.7 option | Title art swivels with a 3D Y-axis rotation on focus. |
| **Hero animation** | 0.0.6.2 | Focused hero selection with defaults. Likely a shared-element morph from tile to top-screen hero. |
| **Page slides / tab transitions** | 0.0.6, 0.0.7 | Animated tab transitions, page slides for WiiSU pages, browsing crossfades, and "transition locks" that block input mid-transition. |
| **Screen swap** | 0.0.7 | A domino transition when swapping the top and bottom screens. |
| **Slideshows** | 0.0.5 | `slide_*` media rotate as a slideshow, with improved slide transitions (0.0.6.2). |
| **Animated media** | various | GIF, animated WebP, Lottie JSON (for platform images) and video backgrounds. A "Pause GIFs when launching app" option exists to save memory. |
| **Low power mode** | 0.0.7 | Reduces animation and heavy media work. Media "warmup and loading policies" defer heavy images during navigation. |

---

## 5. RomM integration

The README says: "If you have a RomM server, you can link your server here as well [onboarding step 4]. RomM support is currently an **experimental** feature."

| Version | RomM changes |
|---|---|
| 0.0.6.2 (Mar 2026) | "Experimental RomM support for downloading on demand/full libraries." |
| 0.0.7 (Jun 2026) | "Added SAF permission recovery to RomM downloads"; "Added RomM collection sync and RomM collection toggle management"; RA "ROM mapping by hash, title, cached details, and **RomM IDs**"; onboarding coverage for RomM. |
| 0.0.7.4 / 0.0.7.5 | Nothing RomM-specific. |

UI strings in the APK's resource table (English versions; German and Spanish translations also exist) reconstruct the feature set:

- **Linking.**
  - The user enters *RomM URL* (placeholder `https://romm.example.com`), *RomM username* and *RomM password*, then picks "Link RomM server", "Re-link" or "Unlink".
  - Validation messages include: "Invalid RomM URL. Use http:// or https://."; "RomM URL, username and password are required"; and **"HTTP server detected: all RomM data is sent unencrypted."**
  - A "beta support" label is shown.
  - The status line reads "Linked: %s (Syncing RomM %d/%d)".
- **Onboarding** (step 4, ROM Import). "Use a RomM server library": "Use RomM instead of a local ROM folder. Link credentials here and continue onboarding normally." There is also a hub card "Link ES-DE or RomM", described as "Link ES-DE and RomM libraries used to import games".
- **Catalog sync.**
  - Labels: "Syncing RomM catalog", "Reload RomM catalog", "Failed to sync RomM catalog".
  - Notifications report progress *with platform name* (`notification_message_syncing_romm_progress_with_platform`).
- **Merge with local consoles.** "Merge RomM consoles with local": "Show RomM games inside matching local consoles when available." RomM platforms are mapped onto iiSU's own console IDs.
- **Collections.** "Toggle RomM Collections", with a count and "No RomM collections available." Users pick which RomM collections to mirror.
- **Asset preload.** "Preload all RomM assets": covers and other media are downloaded in bulk with progress ("Preloaded RomM assets %d/%d").
- **Download on demand.**
  - **On launch:** launching a remote game downloads it first. Messages include `romm_launch_download_queued`, notifications with byte progress, and "ready to launch".
  - **Per item:** "Download all RomM ROMs" or "Delete all RomM ROMs" per console, plus a single-ROM download or delete.
  - **Tile state:** a "not downloaded" indicator on tiles.
  - **Destination:** an Android SAF folder picker, with "RomM needs access to this folder to save downloads", wrong-folder detection and retry.
  - **Errors:** insufficient storage, URL unavailable, not linked, not a RomM entry.
- **RetroAchievements through RomM.** "Get RomM RetroAchievements data" / "Get all RomM RetroAchievements data". RA metadata from RomM is reused, so local hashing is not needed.
- **"RomM (Alternative)"** appears as an option label, probably an alternative source or route in scraping or launch settings; its meaning was not confirmed.

Takeaways for a RomM-first frontend:

- iiSU treats RomM as a **library source next to local folders and ES-DE**, not as the backbone. Your project can do better by making RomM the primary catalog: platforms, ROMs, collections, covers, screenshots, RA IDs, saves and states, and "continue playing".
- Copy the good parts:
  - Merge remote and local entries per platform.
  - Toggle which collections sync.
  - Bulk-preload media.
  - Download on launch with a progress HUD.
  - Mark tiles as "cloud / not downloaded".
  - Offer per-platform "download all".
  - Warn about plain HTTP.
- iiSU authenticates with username and password. RomM also supports API tokens and OAuth; consider token auth for a desktop or mobile client.

---

## 6. Theming and "Theme Media"

### 6.1 User-facing customisation

- **Theme mode:** Light, Dark or System, chosen in onboarding.
- **Theme colour.** The "default theming colour" is picked in onboarding. 0.0.7.4 added **custom UI and selection gradient colours**, tuned separately for light and dark.
- **Theme editor.** Light and dark × Home and second-screen media: backgrounds can be a static image, GIF, animated WebP or **video**, with import, delete, resolution and optimisation controls. Multiple video backgrounds are supported. The 8 bundled loops act as defaults. Background scrim opacity is adjustable.
- **Theme Media / platform icons.** "Use Dark Mode Platform Icons" (Appearance → Theme Media). Users can reset platform icons to default, and there is a toggle for Glass and the glass outline.
- **Platform packs:** see §6.2.
- **Dynamic Borders:** see §6.3.
- **Browsing style and other settings:**
  - Home style: Standard or WiiSU. Browsing style: Standard grid, Carousel or XMB.
  - Icon sizes, per screen.
  - Show or hide ROM, app and console titles and tooltips.
  - Font and weight.
  - Animation settings, Title Swivel and low power mode.
  - Home music and soundbites, and haptic feedback level.
  - Home layout snapshots (export and import).

### 6.2 Platform packs (ZIP import)

Platform packs are managed in-app under Appearance → iiSU Themes.

```
My Cool Pack.zip
└── <pack name shown in app>/
    ├── snes/  icon.png | custom.png | dark_icon.png | dark_custom.png
    │          title.png | customtitle.png
    │          hero.png | hero_1.png | background.png | custombackground.png
    └── nds/   icon.webp, hero.jpg ...
```

- **Formats:** png, jpg, jpeg, webp, gif and **json (Lottie)**.
- **Folder names:** must match a console `shortName` or `alternativeNames` entry from `emuladores.json` (170 platforms are listed on the wiki).
- **Flat names:** runtime-style flat names are also accepted: `<id>.png`, `<id>_custom`, `dark_<id>`, `dark_<id>_custom`, `<id>_title`, `<id>_customtitle`, `<id>_hero`, `<id>_hero_1` and `<id>_custombackground`.
- **Import location:** packs are extracted to `iiSULauncher/assets/platform_packs/<pack_id>/platforms/`.
- **Layering, per asset type, highest wins:**
  1. Manual overrides (`_custom*`).
  2. Imported packs, in the user's order.
  3. Bundled defaults.
  4. Fallback UI.

  A higher pack overrides only the asset types it actually provides.

### 6.3 Dynamic Borders (`assets/borders/border_pack.json`)

```json
{ "version": 9, "id": "default", "displayName": "iiSU Default", "roundRadiusPct": 6.25,
  "consoles": [ { "console": "snes", "border": "SNES.png", "logo": "logo_SNES.png" }, ... ] }
```

- **Files:** 174 consoles, each with a 1024×1024 transparent PNG frame and a separate white logo glyph.
- **Frame design:** a gradient rounded-square stroke plus a top-left notch badge carrying the platform glyph.
- **Settings:** borders can be set globally, per platform or per game. Options are gradients, logo overlay, crop or blur framing, and artwork recentring.
- **Effect:** consistent "iiSU box art" generated from raw square art at runtime.

### 6.4 Starter pack (`starter-v1.2.0` → `iiSU_StarterPack.zip`)

- **Packaging:** 25.0 MB, 397 entries. The same zip is also bundled inside the APK at `assets/iiSU_StarterPack.zip`. It is version-checked and updated through the update catalog ("Starter Pack Updates").
- **Layout:** flat `platforms/` folder containing:
  - **Light icons:** 183 files, `<id>.webp`, 512×512.
  - **Dark icons:** 179 files, `dark_<id>.webp`, 512×512.
  - **Title cards:** 31 files, `<id>_title.webp`, 1280×737. These are the CRT-glass logo cards for the major platforms: nes, snes, sfc, n64, gc, wii, wiiu, switch, gb, gbc, gba, nds, n3ds, virtualboy, psx, ps2, ps3, psp, psvita, xbox, xbox360, genesis, megadrive, mastersystem, gamegear, saturn, dreamcast, famicom, ngp, jaguar and atari_lynx.
  - **Fallback hero:** one `no_console_hero.webp` (1280×778).
  - **Clutter:** `.nomedia` files and a stray Windows `desktop.ini`.
- **Pseudo-platforms** that share the same icon system: `apps`, `android`, `games`, `emulators`, `steam`, `windows*`, `pc`, `ports` and `platform-design`.
- **No manifest JSON.** The schema is entirely naming-based, using the same runtime names as platform packs.

### 6.5 Update catalog (`updates/catalog.json`, read by the in-app updater)

```json
{ "catalogVersion": 1, "generatedAt": "2026-02-23T00:00:00Z",
  "artifacts": { "apk": {"version": "0.0.7.3", "releasePageUrl": "..."},
                 "starter_pack": {...}, "emuladores_json": {...},
                 "supported_emulators_json": {...}, "emulator_options_json": {...} } }
```

- **Stale.** The catalog says APK 0.0.7.3 and starter 1.0.0, while the releases are at 0.0.7.5 and starter-v1.2.0.
- **Missing data releases.** The `emuladores-v0.0.1`, `supported-emulators-v0.0.1` and `emulator-options-v0.0.1` tags **do not exist on the public remote** (`git ls-remote` lists only app and starter tags), and the asset URLs return 404. The bundled defaults inside the APK were used instead (§7).
- **Lesson.** It is a simple, effective pattern: one small catalog JSON pointing to independently versioned data artifacts (app, art pack, emulator DB). Do it with checksums and keep it current.

---

## 7. Emulator database: schemas

These come from the APK's bundled defaults, which are JSON data files.

### 7.1 `emuladores_default.json` (396 KB): console and launch-command DB

There is also an annotated `assets/iiSu/emuladores_default.jsonc` that documents the schema in comments.

```jsonc
{ "consoles": [ {
    "shortName": "nds",                       // canonical id = folder name (ES-DE style ids)
    "alternativeNames": ["ds","nintendods","dsj","dsu","ndsj","ndsu"],   // optional, folder aliases
    "longName": "Nintendo DS",
    "releaseYear": "2004", "releaseDate": "2004-12-01",   // strings; formats vary (YYYY-MM, YYYY/MM/DD)
    "manufacturer": "Nintendo",
    "retroAchievementsId": "18",              // string; "NA" when none
    "romExtensions": [".nds",".NDS",".zip",".ZIP", ...],  // case-sensitive, both cases listed
    "emulators": [ {
        "id": "retroarch",                    // matches supported emulator list
        "name": "RetroArch",
        "routeType": "path",                  // "path" | "uri" (SAF) | "commandDefined" | "fileContent"
        "packages": ["com.retroarch","com.retroarch.aarch64","com.retroarch.ra32"],  // %PACKAGE% candidates
        "commands": [ { "description": "melonDS DS core",
          "command": "%PACKAGE%/com.retroarch.browser.retroactivity.RetroActivityFuture -e CONFIGFILE /storage/emulated/0/Android/data/%PACKAGE%/files/retroarch.cfg -e LIBRETRO /data/data/%PACKAGE%/cores/melondsds_libretro_android.so -e ROM %ROM% --activity-clear-top" } ]
    } ]
} ] }
```

- **Scale.** 178 consoles, 405 emulator entries and 705 commands. 82 consoles have an RA id. Switch has the most options (16), then 3DS (13) and DS and DSi (9 each).
- **Route types.** `path` ×193, `uri` ×198, `fileContent` ×11 (for `.steam`, `.gog` and similar text files whose *content* is the ID) and `commandDefined` ×3.
- **Command grammar.** A compact `am start`-like string: `pkg/activity` plus `-a ACTION`, `-d DATA`, `-e KEY VALUE`, `--es`, `--esa`, `--activity-clear-top`, `--activity-clear-task` and `--no-launcher-category`. MAME4droid adds its own `-rompath`, `-cart`, `-flop`, `-cass` and `-autoboot` arguments.
- **Placeholders** (with counts):

  | Placeholder | Count |
  |---|---|
  | `%PACKAGE%` | 1034 |
  | `%ROM%` | 342 |
  | `%ROM_URI%` | 266 |
  | `%GAMEDIRRAW%` | 75 |
  | `%ROMPATHRAW%` | 75 |
  | `%ROMRAW%` | 57 |
  | `%ROM_PATH%` | 25 |
  | `%ROM_CONTENT%` | 12 |
  | `%GAMENATIVE_GAME_SOURCE%` | 2 |
  | `%GAMENATIVE_APP_ID_INT%` | 2 |
  | `%GAMEHUB_STEAM_APP_ID%` | 2 |
  | `%GAMEHUB_LOCAL_GAME_ID%` | 2 |

  The jsonc also documents `%ROM_DIR%`, `%ROM_NAME%` and `%EXTERNAL_STORAGE%`.
- **Per-console overrides.** Users can override the launch command per console (0.0.7.4) and import emulator configs with validation and rollback.

### 7.2 `supported_emulators_default.json` (16 KB): installed-emulator detection

```json
[ { "name": "AetherSX2", "packages": ["xyz.aethersx2.android"] }, ... ]
```

- 171 entries. Names may repeat with different package sets (for example Azahar).
- Used during onboarding and when adding consoles to auto-detect installed emulators.

### 7.3 `default_emulator_options.json` (361 B): default choice per console

```json
{ "consoles": [ { "shortName": "gb", "emulator": "RetroArch", "commandLabel": "Default",
                  "routeType": "uri", "launchPreference": "Ask" },
                { "shortName": "nds", "emulator": "melonDS (Standalone)", "commandLabel": "melonDS",
                  "routeType": "uri", "launchPreference": "Internal" } ] }
```

- `launchPreference` values seen are `Ask` and `Internal`. This is likely the screen or display preference on dual-screen devices.

### 7.4 Other data

- **`psvita_title_ids.json`** (265 KB): a flat map `{ "PCSE00890": "10 Second Ninja X", ... }` with 5,423 entries. It is used to generate `.psvita` launch files.
- **Accepted folder names** (wiki): a table of 170 platforms in three columns, `Console | Canonical id | Accepted folder names`. Canonical IDs follow **ES-DE's system short names** (`snes`, `nds`, `psx`, `gc`, `n3ds`, ...), which makes ES-DE `ROMs/` trees and media folders work as-is.

**Relevance for a desktop or RomM project.** The Android `am start` grammar does not apply on Windows. The *shape* still carries over: console → emulators → commands, with placeholders, a route type, package or executable candidates, and a per-console default plus an "Ask" option. Map RomM's platform slugs to these ES-DE-style IDs.

---

## 8. Onboarding (11 steps) and what it implies

Steps from the README; resource keys add detail.

1. **Welcome.** Includes background music for onboarding.
2. **Dual Screens.** Shown only when an external or second display is detected. Choose which screen shows what: *Enable dual display* or *Keep single*, with illustrated choices (`enableDS` / `disableDS`). **Y** swaps screens at any time.
3. **Customization.**
   - **Theme:** Light, Dark or System, and the theme colour.
   - **Browsing style:** *Standard grid* or *XMB*, each with light and dark previews.
   - **Home style:** *WiiSU on* or *Standard*.
   - **Toggles:** show ROM and app titles, console tooltips, quick-access tooltips, ROM and app tooltips, core options, and glass outline.
4. **ROM Import.**
   - **ROM folder:** choose it, with scan depth, detected-folder hints and "dual-folder" support.
   - **ES-DE:** link ES-DE metadata.
   - **Asset storage:** choose the media storage root. Changing it moves existing media with progress.
   - **Detected systems:** review them.
   - **RomM:** link a server as an alternative to a local folder.
5. **Quick Access Apps.** Pick Android apps for the Home page, with search and an "ON" badge.
6. **RetroAchievements login.** Username plus Web API key.
7. **Services.** Scraper credentials (ScreenScraper, SteamGridDB, TheGamesDB, iiDB), Discord, and notifications access.
8. **Asset Prep.** Index the library, prepare media and sync metadata and the starter pack. This step has 65 string keys covering progress, errors and recovery.
9. **RetroAchievement Data.** Hash ROMs with a live hash log.
10. **Scrape Pass.** Optional first scrape, with modes *only missing*, *overwrite all*, or overwrite one type (backgrounds, gameplay, icon or title).
11. **Overview / Summary.**
    - **Recap:** display mode, theme, home style, library console count, quick-access apps, connected accounts and RA hashes.
    - **Background work:** "Background work continues" status with cancel buttons for asset prep, hashing and RA preload.
    - **Exit:** "Enter" button.

The current build also has an **optional hub** ("Optional extras before initially booting iiSU"). It shows cards for Appearance, Quick access, Scrapers, RetroAchievements (login and hashes), ES-DE, RomM, Discord, Notifications, More sources and "Skip all", each marked "configured" once done.

UX implications worth copying:

- **Make every step skippable and repeatable.** "Relaunch onboarding" exists, and every action is also available in Settings.
- **Show visual previews of choices** (small light and dark layout thumbnails) rather than text-only options.
- **Run heavy work in the background** (indexing, hashing, scraping) with resumable tasks and recovery. Let the user **enter the UI while it continues**, and show progress in a notifications or tasks panel.
- **Compact it for small screens.** 0.0.7.4 compacted the flow for small handheld displays.
- **For a RomM-first app,** steps 4, 8, 9 and 10 collapse: link the server, sync the catalog, preload media and take RA IDs from RomM. The remaining steps are display, theme and layout, emulator mapping and accounts.

---

## 9. Tech stack (surface-level APK inspection)

### 9.1 Identity

| Item | Value |
|---|---|
| File | `iiSU-Alpha-7.5.apk`, 129,057,172 bytes (GitHub lists "123 MB", meaning MiB) |
| SHA-256 | `0abbfb46…a534`, which matches GitHub |
| Package | `com.iisulauncher` |
| Internal version | `versionName` "0.1.6.1", `versionCode` 9 (the marketing name is "Alpha 7.5") |
| SDK levels | minSdk **30** (Android 11), targetSdk 34, compileSdk 36 |
| Build | Android Gradle Plugin 9.1.0; git revision embedded |
| Application class | `com.iisulauncher.LairLauncherApplication` |

### 9.2 Engine and libraries

- **No game engine.** There is no Unity, Godot, Flutter or React Native.
- **UI.** Native Kotlin with **Jetpack Compose**:
  - compose-ui 1.10.2, material3 1.4.0 and material-icons-extended.
  - activity-compose, navigation-compose 2.7.7 and lifecycle-runtime-compose.
- **Rendering.** The 0.0.7 notes mention a "new renderer … lower recomposition", which suggests custom Compose drawing for the grid and XMB. This was not verified.
- **Architecture and data:**
  - Dependency injection: Hilt and Dagger 2.59.2.
  - Database: Room 2.6.1 on SQLite.
  - Preferences: DataStore.
  - Background jobs: WorkManager 2.9.1 (scraping, hashing, backups).
  - Concurrency: kotlinx-coroutines 1.10.2.
  - Startup: baseline profiles through profileinstaller, and core-splashscreen.
  - Other AndroidX: androidx.window 1.5.0 (displays and foldables), webkit (the Web widget), browser / Custom Tabs, media 1.7.0 and documentfile (SAF).
- **Media.** `assets/shaders/*.glsl` match AndroidX **Media3**'s effect and transformer shader names (HDR, SDR, OETF, LUT, separable convolution, thumbnail strip). This suggests Media3 or ExoPlayer for video backgrounds. Lottie is implied by the "Lottie JSON" support in platform packs.
- **Networking.** OkHttp3. The iiDB docs show OkHttp and org.json.
- **Native libraries** (all 4 ABIs: arm64-v8a, armeabi-v7a, x86, x86_64):
  - `libdiscord_partner_sdk.so` and `libdiscord_jni.so`: the Discord Social SDK (friends, DMs, presence and voice; hence `RECORD_AUDIO`).
  - `librcheevos_jni.so`: RetroAchievements hashing (rcheevos).
  - `libz.so`, `libc++_shared.so`, `libandroidx.graphics.path.so` and `libdatastore_shared_counter.so`.
- **Manifest components:**
  - **`StartupSafeModeActivity`:** the LAUNCHER and HOME entry point with a crash-safe mode, plus an `EarlyCrashCaptureProvider`.
  - **`MainActivity`:** handles deep links `iisu://nightly-auth`, `iisu://google-calendar-auth` and `network.iisu.native:` (account auth).
  - **`SecondaryHomeActivity`:** handles `SECONDARY_HOME`.
  - **Display helpers:** `DisplayImeFocusActivity` and `RootlessExternalBackstopActivity`.
  - **`LauncherKeepAliveService`:** a special-use foreground service with the stated purpose "Keeps iiSU dual-display restore state alive while an externally launched app is active".
  - **`SystemNotificationListenerService`:** puts system notifications into the in-app bell.
  - **Discord SDK:** an auth activity and a foreground service.
- **Permissions:**
  - `MANAGE_EXTERNAL_STORAGE` (all-files access), `POST_NOTIFICATIONS`, `INTERNET` and `ACCESS_NETWORK_STATE`.
  - `READ_CALENDAR` (calendar widget), `RECORD_AUDIO`, `REORDER_TASKS`, `VIBRATE`, `REQUEST_INSTALL_PACKAGES` (self-updater), `BLUETOOTH_CONNECT`, `WAKE_LOCK` and `RECEIVE_BOOT_COMPLETED`.
  - Several foreground-service types.
  - A `<queries>` entry for all LAUNCHER intents (the app list) plus JoiPlay packages.
- **Resources.** Names are obfuscated (R8 resource shortening). The UI ships English, Spanish, German and Chinese strings.

### 9.3 APK size breakdown (stored bytes)

| Component | MB | Share |
|---|---:|---:|
| Native libs, all 4 ABIs | 41.3 | 32% |
|   of which the Discord Social SDK | 34.7 | 27% |
|   of which rcheevos | 1.7 | |
|   of which other native (libc++, zlib, …) | 4.9 | |
| Bundled starter pack zip (platform icons and titles) | 25.0 | 19% |
| Home music (8 OGG tracks) and domino SFX | 15.6 | 12% |
| Background loop videos (8 × 15 s MP4) | 14.9 | 12% |
| Dex bytecode (2 files) | 13.6 | 11% |
| UI images in `res/` (364 PNG, 37 WebP, 110 nine-patch) | 8.2 | 6% |
| Dynamic border pack (349 PNG and JSON) | 3.8 | 3% |
| `resources.arsc` (multi-language strings) | 3.6 | 3% |
| UI SFX (WAV) | 2.0 | 2% |
| Fonts, JSON data, XML, META-INF, other | about 0.7 | 1% |
| **Total** | **128.6** | |

Observations:

- About 70% of the APK (about 90 MB) is optional content: the Discord SDK across 4 ABIs, the art pack, music and videos.
- A universal APK with x86 builds roughly doubles the native weight.
- For your project, consider **downloadable content packs** and per-ABI or per-platform builds, and keep the core binary small. A Rust core plus a GPU UI can be around 15–30 MB.

---

## 10. Design notes for "comparable but original"

**Reuse these patterns.** They are generic interaction ideas and are fine to adopt:

- The thin HUD frame of a status pill, title pill, nav dock and hint cards, with trigger and bumper key badges attached to the pills they control.
- Swappable layouts over the same data: a uniform grid, paged mixed-size "home" tiles with widgets, and a vertical or horizontal XMB.
- On dual screens: a media-only showcase screen and an interactive screen. Launch to either; keep the launcher alive on the other.
- Context-sensitive quick menu on Select, built from a hero action and grouped rows.
- Glass panels over blurred, focus-reactive backgrounds with an adjustable scrim; a gradient focus ring; staggered "cascade" transitions; and sound and haptic feedback tied to focus.
- Layered asset resolution: user override, then packs, then defaults, then fallback. Light and dark asset variants. A platform-frame overlay generated at runtime from raw square art.
- A small update catalog that versions the app, the art pack and the emulator DB separately.

**Do not copy:**

- The iiSU, iiDB or Shopii names and the logo.
- Bundled art: platform icons, title cards, border PNGs, background videos, music, sounds, fonts licensed to them, and the Console Sans font unless you license it yourself.
- The specific "iiSU border" box-art style, and their exact palette and gradient pairings.
- The Wii, Wii U and XMB trade dress beyond the generic layout idea.

**Make it your own.**

- Choose your own accent gradient and texture motif (iiSU's signature is the dot grid; pick a different micro-texture or none).
- Choose your own platform-glyph language and your own motion signature (for example a spring "lift" instead of a domino cascade).
- Build your own background generator (procedural shader backgrounds would weigh almost nothing compared with 15 MB of MP4s).

---

## 11. Open questions for you

1. **Layouts:** which ones do you want at launch: the uniform grid, the paged mixed-size home with widgets, the XMB (vertical or horizontal), or all three over the same data?
2. **Dual screens:** is dual-screen support (top media and bottom controls, launching to either screen) in scope for Android v1? On Windows it would mean multi-monitor.
3. **Light and dark:** do you want both as first-class modes with user-tunable accent and selection gradients? Or one signature look?
4. **Backgrounds:** do you want focus-reactive backgrounds (game art plus blur plus scrim), video and animated backgrounds, procedural backgrounds, or a mix? What is your performance budget for low-end handhelds?
5. **Platform art:** will you commission your own icon set (and dark variants), or rely on RomM, iiDB or SteamGridDB artwork? Do you want an auto-generated platform frame on box art, like Dynamic Borders?
6. **RomM scope:** browse and stream metadata only, or also download on launch, bulk download, delete local copies, collections sync, saves and states sync, and RA through RomM? Do you want local folders as a secondary source, and ES-DE import?
7. **Social:** RetroAchievements (tab, widgets, hashing) is core to iiSU. Is it core for you, and should RA data come from RomM? Do you want any social or Discord features at all?
8. **Home music, soundbites, UI SFX and haptics:** in scope, and should they be user-replaceable?
9. **Theming:** do you want a theme and asset-pack format (layered ZIP packs with a manifest) from the start?
10. **iiDB:** would you use iiDB's public API (a per-user API key, CC BY-SA metadata, artwork under separate terms) as a supplementary artwork source?
11. **Onboarding:** a linear wizard like iiSU's 11 steps, or a short "link RomM, then pick a look" flow plus an optional hub?
12. **Emulator launching on Windows:** do you want an iiSU-like JSON emulator DB (console → emulators → command templates with placeholders), or a different launcher model (RetroArch-first, or bundled cores via libretro)?

---

### Sources

- Repo: https://github.com/iisu-network/iiSU (README, `updates/catalog.json`, `.github/assets/*`). Release asset names came from `https://github.com/iisu-network/iiSU/releases/expanded_assets/<tag>`.
- Website: https://iisu.network, /faq, /gallery, /news and the release posts 0.0.4 through 0.0.7.5 plus the iiDB posts, /wiki/scraping/platform-packs, /wiki/getting-started/accepted-folder-names, /wiki/scraping/game-box-art, /wiki/scraping/group-icons, /wiki/adding-games/adding-steam-games-to-iisu, /wiki/iidb/* and /wiki/iidb-developers/*, and /rss.xml.
- Binaries, inspected at the surface only: `iiSU-Alpha-7.5.apk` (release 0.0.7.5) and `iiSU_StarterPack.zip` (release starter-v1.2.0).
- Press, for context only: [retrododo, 0.0.7 coverage](https://retrododo.com/iisu-007-is-here-with-some-welcomed-upgrades/), [retrohandhelds.gg](https://retrohandhelds.gg/iisu-alpha-brings-new-features-and-new-visuals-on-board/), [newreleases.io 0.0.6.2](https://newreleases.io/project/github/iisu-network/iiSU/release/0.0.6.2).
- Working files, scripts, frames and contact sheets are in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/` (`downloads/iisu/`, `frames/iisu/`, `scripts/`).
