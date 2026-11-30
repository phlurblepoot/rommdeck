# Cocoon Shell (CocoonFE): home screen, motion, theming and stack

Research for a new Rust emulation frontend (Windows and Android first) with a RomM server as its main library. This document covers how Cocoon's home screen looks and moves, how its themes work, how its platform and emulator catalogue is built, and what the Android app is made of, so we can design something comparable but original.

Date of research: 2026-11-30. Cocoon version studied: **3.12** (APK `cocoon-312.apk`, sha256 `dc2d5fb8…bd18`, verified).

---

## 0. Key takeaways

1. **Layout model.** Cocoon is a 3DS-inspired, "playful but modern" launcher. On a dual-screen device, the **top (external) screen is a full-bleed "hero"** for the focused item: artwork, a positioned logo and info badges. The **bottom (main) screen holds a free-form grid** of rounded tiles: games, folders, Pod and app shortcuts, and widgets. A floating **dock pill** sits at the bottom of the grid and two **status pills** sit in the top corners. On a single screen the hero and grid share one display through a configurable "hero split", or the hero becomes the wallpaper behind the grid.
2. **Grid model.** The grid can be **paged** (Page Mode, with rows and columns set per page) or **continuous**. It is zoomable (pinch or controller), from one to five rows. Tiles and widgets have **multi-cell sizes** (1×1, 2×1, 2×2 and so on). The neighbours reflow while you edit. One-row zoom has four styles: **Standard** (focus anchored at the left), **Carousel** (focus fixed in the centre), **Cover Flow**, and **Docket** (added in 3.12; an XMB-like row of folders whose games expand downward).
3. **Motion.** Motion is spring-driven and quick. The dual-screen **swap** fits an underdamped spring almost exactly: **damping ratio about 0.75 and natural frequency about 10 rad/s**. That gives a peak about 470 ms after the start, a 2.8% overshoot and a settle at about 800 ms. **Cursor steps take about 130–170 ms.** Hero art **crossfades** between items. The selected tile **grows** while the old one shrinks. Launching a game **dims everything except the chosen tile and logo** before handing off to the emulator.
4. **Theming** is modular and fully documented. A `theme.json` holds metadata, 24 colour tokens (gradients, tile, text, toggle, shadows, accent and selection), about 22 display settings (icon roundness and scale, hero style, cursor style, dock, **Glass**: blur, refraction, tint, rim) and music settings. Folders beside it hold wallpapers (image, GIF or video), 22 named sound effects, music, per-platform icon overlays (`mask.png` and `overlay.png`) and smart-folder art (icon, hero and logo). A theme can **reference separate asset packs** through `asset_refs`. Users can mix colours, wallpapers, icons, folder art, sounds and music from different themes. **Silk** is the store: a Cloudflare Worker API with Discord login and staff approval. It lists 412 themes and 783 asset packs. **The most-downloaded theme (106k downloads) is an iiSU reinterpretation.**
5. **Stack.** The app is native **Kotlin and Jetpack Compose** (Compose 1.11, Material3 1.4) with Room, DataStore, WorkManager, Ktor and OkHttp, Media3 (video), JavaSteam and the Discord Social SDK. The **Theme Studio** web editor is **Compose Multiplatform compiled to WebAssembly**, so it presumably shares the app's UI code for its live preview. The 218 MB APK is mostly **media**: 64 MB of background music, 44 MB of images, 35 MB of Discord native SDK, 33 MB of video wallpapers and 16 MB of icon font. Code is only about 15 MB compressed.
6. **Relevant to us: Cocoon is building a RomM client.** The 3.12 build ships a *disabled* **"Amber" Pod**. Its strings show that it browses a RomM library, downloads games, pulls a game's save from RomM before launch and pushes it back afterwards. It uses a browser device-approval sign-in and requires **RomM 5.5 or newer**. A save-location rules file (`save_rules.yaml`) maps emulators to save folders. There is also a "Hive" Cocoon account service. See section 8.7.

---

## 1. Sources and method

| Source | What I used |
|---|---|
| `/home/user/kansomirai/cocoonfe` (repo) | README, `updates.json`, 116 platform YAMLs (115 platforms plus `retroarch.yaml`), `tools/`, `.github/workflows`, `banner.png`, `banners/au-3-12.png`, `screen_swap_compressed.mp4` (269 frames at 60 fps, 1916×1074) and `screen_swap.gif` (the same clip at 15 fps) |
| cocoon-shell.com | Home, `/news/cocoon-3/`, `/news/cocoon-3-1`, `/news/cocoon-3-12`, all 30 `/wiki/*` pages (especially **`/wiki/theme-json-reference`**), `/themes/`, `/themes/create/` (Theme Studio), 42 article screenshots and 7 news videos |
| Silk API (`silk-pod-api.smokingteargas.workers.dev`) | Public `GET /themes` and `GET /assets` listings (JSON), and `/studio/access` (capabilities) |
| APK, surface level only | `unzip -l`, `META-INF/*.version` files, the manifest decoded with a small binary-XML parser, string resources in `resources.arsc`, and non-code assets (fonts, JSON, YAML, wallpapers, sounds, images, GLSL file names) |

**Legal boundary.** No dex or smali was decompiled or disassembled, and nothing from `classes*.dex` or `assets/enhanced-access/classes.dex` was read. Native libraries were identified only by file name. No APK assets were copied into the project; the reference images below are website screenshots or frames from the repo and news videos. The Silk store's inline JS is obfuscated; I decoded only its string table (as data) to find endpoint names, then used the public JSON listings.

Reference images saved for you (in `/home/user/research/images/cocoon/`):

| File | Shows |
|---|---|
| `01-home-dual-screen-light-dark.jpg` | Dual-screen home, light and dark (official preview images) |
| `02-home-single-screen-widgets.jpg` | Single screen with hero wallpaper, Recently Played and music widgets, folders, games and the dock |
| `03-glass-surface-material.jpg` | The "Glass" surface material on pills and tiles |
| `04-game-info-tabs.jpg` | Game Info, Achievements and Activity Log tabs |
| `05-screen-swap-contact-sheet.jpg` | Dual-screen swap, every second frame (33 ms steps) |
| `06-one-row-carousel-transitions.jpg` | One-row Carousel: fixed focus frame, row sliding under it, hero crossfade |
| `07-docket-and-single-screen-info.jpg` | Docket (3.12) and the single-screen game info flow |
| `08-edit-grid-resize-sequence.jpg` | Edit Home: enter, resize a game 1×1 → 2×1 → 2×2, exit |

---

## 2. Visual language

- **Overall tone:** soft, rounded and toy-like (the team cites the 3DS home menu), with a modern flat-plus-depth finish. The mascot "Grub" (a pixel caterpillar) and "critters" appear in the Start menu, Settings tips and empty states.
- **Typography:** **Nunito** (rounded sans) throughout since 3.12, bundled in 8 weights. The website uses Poppins, Inter and Manrope. Icons: **over 120 custom Cocoon icons** (since 3.0), plus a bundled 15 MB *Material Symbols Rounded* variable font. Icon Style is **Colorful** (each icon in its own colour; the default), **Accented** (follows the accent colour) or **Flat** (monochrome).
- **Tiles:** rounded squares with configurable corner radius (`icon_roundness` 0–0.5) and art inset (`icon_scale`). They have a tile background and border colour, a soft drop shadow, and light and dark inner shadows for a slightly raised, embossed look. The **selected tile grows** (the relationship is set by `hover_scale`) and gets an **accent-gradient ring with a glow**.
- **Folders** are tiles shaped like a **folder with a tab**, filled with a vertical gradient in a per-platform colour and carrying a white outline glyph (3DS, gamepad, Game Boy, Switch and so on). The ten named folder colours are `breeze` (light blue), `coral` (red-pink), `stormy` (blue), `dawn` (orange), `sunflower` (yellow), `mint` (green), `wisteria` (purple), `orchid` (magenta), `slate` (grey) and `obsidian` (dark). A platform YAML can also give a custom two-colour gradient.
- **Pills everywhere:** the status bar, corner button hints, the dock, the info-tab bar and the toolbars are all floating rounded "pills" with button glyphs (LB, RB, X, Y, SL). These pills are what the Glass material is applied to.
- **Background:** the default wallpaper is a **slowly animated video** (60 s loop) of a soft gradient with a pattern of **slanted, rounded parallelogram tiles**. The same motif is used on the website and in Pod art. It ships in light, dark and OLED variants at 60, 30 and 10 fps, plus 960×540 "compact" versions for low-end devices; the "Smooth (60 FPS)" and "Battery saver (10 FPS)" settings choose between them.
- **Modes:** Light, Dark, OLED (true black) and System. The accent is a **two-stop gradient** (start and end) plus a glow colour. Custom accents can be picked with a pipette or entered as hex.

---

## 3. Home screen

### 3.1 Dual-screen layout (AYN Thor, RG DS, AYANEO Pocket DS)

![dual screen](images/cocoon/01-home-dual-screen-light-dark.jpg)

**Top (external) screen = hero.** Full-bleed art for the focused game or folder (`hero_display_style` is `VIGNETTE`, `FULLSCREEN` or `NONE`). The game **logo** is placed on it; position and size can be set per game since 3.0, with optional logo motion. Overlays on the hero:
- **Top-left social pill:** an `LB` hint, your avatar, the number of friends online and the number of unread messages.
- **Top-right status pill:** an `RB` hint, the notification count, Wi-Fi, a battery icon showing its percentage (it flashes "!" below 10%) and the clock.
- **Bottom-left badges:** coloured chips for achievements (trophy, e.g. 12/45), tracked playtime (6h 32m), HowLongToBeat (8 Hours) and a green "Great" check badge (apparently a rating or status).
- **Bottom-right:** a small pill with a swap-screens icon and an info (i) button.

**Bottom (main) screen = grid.** In the stock preview it shows folder tiles in the first row, then Pod shortcuts (Picnic, a keyboard, Log, Silk, Settings) and games. The selected game is noticeably larger, with a green accent ring and glow. **The grid bleeds off the right edge**, with a partial column visible, to show that it continues. The **dock** is a centred pill at the bottom holding the App Drawer button (a four-dot "flower") and app shortcuts (up to five slots). The **corner hints** (`⇅ X` = swap screens, `Y ✎` = item menu or edit) auto-hide by default.

Other dual-screen behaviour:
- **Swap Screens** (X, when shown) moves hero and grid between displays (section 4.1). `Reverse Display Roles` sets which display is "main".
- Games, folders and apps can each be set to launch on a chosen display.
- **Now Playing:** while a game runs on one screen, the other shows its art, session info and dock access. There is also a Now Playing bar for suspended or running games on the grid.
- Silk, Settings, Log and Picnic all use the second screen for **live previews**: settings on one screen, a preview of the result on the other.
- **Single Screen Mode** toggle (in the status panel on the Thor): pick a screen, and Cocoon turns the other one off and relayouts.

### 3.2 Single-screen layout

![single screen with widgets](images/cocoon/02-home-single-screen-widgets.jpg)

- The **hero and grid share one display.** Hero Settings sets the **split** between them, the information box and the artwork placement. Alternatively, **Hero Wallpaper** puts the focused game's art behind the whole grid, with a dim that changes per hero. That is what the screenshot above shows: Gunvolt art behind Recently Played and music widgets, folders and games.
- The grid has **one to five rows**. Two rows are suggested on a single screen at setup.
- **One-row views** (Settings → Grid & layout → Grid settings → One-row view):
  - **Standard** ("Plain row"): the hero band sits on top and a row of small tiles runs along the bottom. The **focused tile is large and anchored at the left**; the row scrolls past it.
  - **Carousel:** the **focus frame stays fixed in the centre**. The row slides under it, the outgoing tile shrinks and the incoming one grows into the frame. See image 06.
  - **Cover Flow:** a third style (named on the site; not clearly visible in the low-frame-rate demo).
  - **Docket** (3.12, "XMB-inspired"): a horizontal row of folder tiles along the top. Pressing down **expands the selected folder's games as a vertical column** beneath it. A card beside the column shows the title (in the accent colour), the platform and developer, and the description, with the hero art faded in behind. See image 07.
- When a **Pod or folder** is focused in a one-row view, the hero area shows a small label card (for example "Silk Store / Pod" or "Steam / Folder") instead of art.
- The dock can **auto-hide** (it appears when you move down) or **sit at the top**. When it is at the top, the status pills move to the bottom and their panels open upward.
- **Single-screen game info** (3.12): press X or Select on a game to open it full screen on its art. A bottom pill shows `B ←  Title  [A ▶]`; press X again to slide up the info card and tabs.

### 3.3 The grid in detail

- **Item types:** games, regular folders, smart folders, Android apps, Pod shortcuts (Log, Picnic, Silk; unreleased: Flutterkey, Leaflet, Amber), a Settings shortcut, and widgets (Cocoon widgets or native Android widgets).
- **Sizes:** games and widgets can be resized like widgets (2×1, 2×2 and so on; see image 08). A big game tile shows its hero crop, and the edit cursor has a "hero pan" button to choose the crop.
- **Zoom:** pinch, or configured controller buttons. Since 3.1, "Home and each folder keep one layout". Other zoom levels **compact the layout automatically** (close the gaps, fit widgets that have a size for that zoom) and are **locked for editing**. In 3.0, each zoom level had its own saved layout; the migration asks which layout to keep. You can "Make a layout for this zoom" to unlock one.
- **Page Mode vs scrolling:** Page Mode gives discrete, swipeable pages with set rows and columns per page ("Delete page", "Reorder pages" and "Save page order" exist). There is an option for the grid to span the full height, with overflow tiles flowing off-screen to be scrolled to. "Scroll Home smoothly instead of snapping between pages" switches to continuous mode.
- **Edit Grid** (Start → Edit Grid, or hold A, or long-press a tile): the grid zooms out a little, **non-selected items wash out**, and the selected item gets an **edit cursor** with a remove badge and a resize handle. Neighbours **move out of the way** as you move or resize. X removes and there is undo. Hold A to multi-select, then scrape, move or remove together. **Manual sorting is required for free placement**; other sorts are A–Z, Recently Played, Most Played, Date Added and Platform.
- **Presets** (3.12): save the whole Home (layout, widgets, dock, theme and wallpapers, plus its own game list and manual folders) and switch between them (Start → Manage presets).
- **Crowns** on game icons mark completed or fully achieved games.

### 3.4 Folders and smart folders

- **Regular folders** hold games you choose; games can be in several folders through shortcuts. Folders nest, with a breadcrumb and Back. A folder can have its own sort, launch display, jingle and art (colour, built-in symbol or platform icon, or custom icon, hero and logo).
- **Smart folders** fill themselves from a rule: Favorites, Android Games, Emulators, Platform, Genre, or Custom. Asset keys also include `recent`, `most_played`, `unplayed` and `newly_added`.
- **Library style at setup:** **Smart Folders** (one folder per platform, automatically) or **Simple Mode** (every game directly on Home). "Smart Subfolders" mirrors ROM subdirectories.
- **Floating vs full-screen folders:** a folder opens either as a floating window over Home (titled `← GameCube` with a sort pill) or as a full-screen menu.

### 3.5 Widgets

Clock (analog, digital or flip), Recently Played, Music Player (controls the current Android media session), Last Played, Random Game, Playtime (weekly), Picnic (recent or favourite screenshots), RetroAchievements (profile and progress), Image Pin (image or GIF, including ThemePlaza badges), Blank (reserved space), and **native Android widgets** (the app holds `BIND_APPWIDGET`). They are added through Start → New → Add Widget. Each widget offers a set of sizes, and it shows at every zoom level it has a size for.

### 3.6 Panels and menus

- **Status panel** (RB): quick toggles (Wi-Fi, Bluetooth, Do Not Disturb, others, Settings), a brightness slider, and a combined Cocoon and Android notification list with "Clear all".
- **Social panel** (LB): Discord friends and their activity, Steam friends, Steam chat, and Android conversations (Discord or any messaging app) with inline reply.
- **Start menu:** a left sheet over a dimmed and blurred Home, listing Apps, Sort, New ▸, Edit grid, Search, Share your setup and Cocoon settings, with Grub in the corner. Modal dialogs are small cards with button-glyph choices (for example `Y External`, `A Main`, `B Cancel`).
- **App Drawer:** search or browse installed apps; Y offers add to Home or dock, rename or re-art, treat as game (to track playtime) and choose a launch display.

### 3.7 External displays

Settings → System & Advance → External Display Docking offers **Automatic**, **Always Dock** (treat the displays as one single-screen layout) and **Never Dock** (keep the second display separate). A docked big screen can use **up to five rows**. Each display can have its own wallpaper. Technically, the second screen is a separate activity, `ExternalDisplayActivity`, registered as `SECONDARY_HOME` (see 8.4).

---

## 4. Motion and animation

### 4.1 Screen swap (measured)

![swap](images/cocoon/05-screen-swap-contact-sheet.jpg)

`screen_swap_compressed.mp4` is a marketing clip with two device "screens" floating on the pattern background. It contains two swaps: frames 58–110 and frames 210–262.

What happens:
1. Both screen cards travel in **straight lines toward each other's slot**. The hero card (top, 16:9, about 800×448 px in the clip) is in front and moves down; the grid card (bottom, about 528×447, which is the Thor's 1240×1080 ratio) moves up behind it.
2. **Size and aspect morph continuously** along the path; there is no extra shrink or "lift" at the midpoint. Near the middle (about 170 ms) the hero card completely covers the grid card.
3. The cards separate into the swapped slots, and the **content reflows to the new aspect**: the grid shows 7 columns on the wide screen instead of 5, and the hero re-crops.
4. A small overshoot follows, then a slow settle.

Tracking the status pill on the hero card (normalised travel, 0 to 1, 504 px):

| t (ms from start) | 67 | 133 | 267 | 450 | 500 | 650 | 800 |
|---|---|---|---|---|---|---|---|
| progress | 0.19 | 0.48 | 0.89 | 1.03 (peak) | 1.03 | 1.01 | 1.00 |

This fits a **damped spring with ζ ≈ 0.75 and ω_n ≈ 10.2 rad/s** (unit-mass stiffness about 104, damping coefficient about 15) to within about 3% at every sample: a 2.8% overshoot at about 450–480 ms and a settle by about 800 ms. In Jetpack Compose terms that is `spring(dampingRatio = 0.75f /* DampingRatioLowBouncy */, stiffness ≈ 100f)`.

*Caveats:* this is a promotional composite, so the cards' paths are a stylised view of something that really happens across two physical displays. However, the 3.1 notes confirm an in-app swap animation ("Swapping screens with a folder open plays the swap animation"), and a `screen_swap` sound effect exists. The clip may also have been time-scaled.

### 4.2 Focus movement and cursor

- **Cursor styles** (`cursor_style`): `ANIMATED`, `OUTLINED`, `ALTERNATIVE_ANIMATED` and `ALTERNATIVE`. That is an outline ring or a **corner-bracket** cursor, each either static or animated (described as making "your interface feel alive"). `highlight_thickness` runs 0.5–1.0. The selection can have its own gradient (`selection_gradient_*`) or follow the accent.
- **Step timing:** in the 30 fps Docket video, single cursor steps show motion for **about 130–170 ms**, and bigger view changes (folder expand, opening info) for **about 330–370 ms**. The 8–10 fps one-row demos complete each step within one or two frames (≤ 250 ms).
- **Scaling:** the newly focused tile grows (the selected icon "takes up the entire available space" by default in 3.0) while the previous one shrinks back. In Carousel the focus frame stays still and the content slides; in the grid the cursor moves.
- Holding LT or RT repeats jumps through the grid or a list (3.12).

### 4.3 Hero transitions

- The hero **crossfades** (both images visible blended in a single in-between frame) when focus changes.
- **Logo motion:** Settings → Personalization → Hero Settings has "Game logo animations" and "Folder logo animations", plus "Hero animation speed" and "Logo animation speed" (the styles' names are not exposed in what I inspected).
- 3DS banners scraped from game files "turn and move like they do on the 3DS home menu" (3.12).
- Animated artwork (GIF or video heroes and wallpapers) is supported. **Disable Animated Assets** shows first frames only, and is on by default on slow devices.

### 4.4 Launch animation (3.1)

The release notes say "the game's artwork grows to fill both screens as it opens". In the 30 fps demo, the visible effect is a **spotlight dim**: within about 300 ms the grid, pills and hero background fade to black, leaving only the **selected tile** (bottom) and the **game logo** (top) lit. The logo holds for about 0.5 s and fades over about 0.3 s, then the emulator's splash appears. When the user returns, Cocoon goes back to the game they were playing. A `launch` sound plays.

### 4.5 Other motion

- **Edit grid:** a zoom-out and wash-out on entry; tiles push neighbours aside while resizing (image 08).
- **Panels and menus:** the Start menu slides in from the left over a blurred dim. The status panel drops from its pill.
- **Suspend and resume** (3.1, Enhanced Device Access on AYN, Retroid and some AYANEO devices): Home in a game suspends it onto Home "showing where you left off"; a suspended game sits in the bottom-left corner on a single screen.
- **Global knobs:** "UI animation speed" ("Speed for menu, dialog, and transition animations"; the options include Slow and Fast), "Animation Style", "Now Playing Style", and the video-wallpaper fps choice.
- **Sounds tied to motion:** `navigate`, `select`, `back`, `folder_open`, `folder_close`, `launch`, `screen_swap`, `grid_zoom_in`, `grid_zoom_out`, `reorder_pickup`, `reorder_place`, `open_edit`, `pop`, `slider_increase`, `slider_decrease`, and others (full list in 6.3.6).

**Overall feel:** snappy steps (about 150 ms) with soft, slightly bouncy springs on bigger layout moves (ζ ≈ 0.75). It is never a long glide. Fades are used for content swaps (hero), and scale is used for focus.

---

## 5. Game info screen

![info tabs](images/cocoon/04-game-info-tabs.jpg)

On dual-screen and wide layouts, the hero stays at the left with the logo, and a **card panel** sits on the right. A **tab-bar pill** at the bottom right holds swap, **Info**, **Achievements** and **Activity**; **Media** became its own tab in 3.12. The **active tab expands** into a coloured chip with a label or value: grey "Info", orange "4/79" for achievements, blue "23h 32m" for activity. Inactive tabs show icons only. On the Achievements and Activity tabs, the hero art **blurs**.

| Tab | Content |
|---|---|
| **Game Info** | Title in the accent colour; HowLongToBeat chips ("12h to beat", "15.5h to complete"); source or platform icon · developer · release date; the description. Before 3.12, also a screenshot and video strip (accent ring on the focused thumbnail, R to expand). |
| **Media** (3.12) | Screenshots and gameplay or trailer video |
| **Achievements** | "Recent Achievements" with a total count; the newest achievement shown large with its name and description, then a grid of badges (locked ones greyed). RetroAchievements and Steam. |
| **Activity Log** | Play Time, Times Played, Average Play Time, First Played and Last Played rows, and a **weekly bar chart** (accent-gradient bars, with today highlighted). |

Editing (Y → Edit) covers title, description and release details, play sessions, icon, hero, logo, screenshots and video, the player (emulator) override, the launch display, favourite, the jingle and the RetroAchievements match. There are an asset picker (SteamGridDB, LaunchBox, IGDB and ScreenScraper, or upload) and per-game logo positioning. **Jingles** are short sounds that play when you pause on a game, from community GitHub repositories (an `index.json` mapping a platform to `[{name, file, regex?}]`) or from local files.

---

## 6. Theming

### 6.1 Model

A **theme** sets colours, wallpapers and display settings, and optionally music, volumes and sounds. **Asset packs** are separate, shareable items in four categories: `icon_overlays`, `smart_folders`, `sounds` and `music`. In the Theme picker, users **combine a base theme with any packs**, and the parts are applied independently. The user's own custom files take priority over the active theme, and "Clear Assets" removes selected parts. Theme *settings* are applied once, when the user chooses to apply Theme Settings, and stay editable afterwards. Built-in base themes: Light, Dark, OLED and System. Since 3.12, the Theme page shows a **live preview of Home**, and you can tap a part of the preview to change only that part.

### 6.2 Package layout (`Cocoon/themes/<id>/` or a ZIP)

```
my-theme/
├── theme.json
├── preview.png
├── wallpapers/            main.webp, external.mp4   (image, GIF or video; "main"/"bottom", "external"/"top")
├── sounds/                navigate.ogg, …           (WAV, MP3, OGG, M4A, FLAC)
├── music/                 …
├── icon_overlays/<platform>/   mask.png, overlay.png
└── smart_folders/
    ├── favorites/              icon.png, hero.png, logo.png
    └── by_platform/<platform>/ icon.png, hero.png, logo.png
```

Install by Settings → Personalization → Theme → **Import ZIP**, or by dropping the folder into `themes/` and restarting. User-level overrides live outside the theme, for example `Cocoon/icon_overlays/<platform>/`.

### 6.3 `theme.json` schema (from `/wiki/theme-json-reference`, checked against live Silk data)

Every field except `name` is optional; omitted values leave the user's current values unchanged. Enums are case-insensitive. Example:

```json
{ "name": "My Theme", "author": "Your Name", "version": "1.0.0", "description": "Short description",
  "credits": "Optional asset credits", "website": "https://example.com", "theme_mode": "DARK",
  "wallpaper_main": "main", "wallpaper_external": "external",
  "color_scheme": {}, "settings": {},
  "music_mode": "PLAYLIST", "music_playlist": "music/one.mp3||music/two.mp3", "music_playback_mode": "SHUFFLE",
  "sfx_volume": 0.8, "music_volume": 0.5, "jingle_volume": 0.7, "asset_refs": [] }
```

**6.3.1 Metadata:** `name`, `author`, `version`, `description`, `credits`, `website`, and `theme_mode` (`LIGHT`, `DARK`, `OLED` or `SYSTEM`).

**6.3.2 `color_scheme`** (`#RRGGBB` or `#AARRGGBB`; live themes also use CSS `rgba(r,g,b,a)` strings):

| Token(s) | Purpose |
|---|---|
| `background_gradient_start`, `background_gradient_end` | Main background gradient |
| `card_gradient_start`, `card_gradient_end` | Cards, dialogs, panels |
| `text_primary`, `text_secondary` | Text |
| `icon_tint` | Default flat icon tint |
| `tile_background`, `tile_border` | Game and app tiles |
| `toggle_off_gradient_start`, `toggle_off_gradient_end` | Toggle track when off (`toggle_on_*` also appears in one live theme) |
| `toggle_thumb_gradient_start`, `toggle_thumb_gradient_end` | Toggle thumb |
| `drop_shadow`, `inner_shadow_light`, `inner_shadow_dark` | Depth |
| `success`, `warning`, `divider` | Semantic colours |
| `accent_gradient_start`, `accent_gradient_end`, `accent_glow` | Accent override |
| `selection_gradient_start`, `selection_gradient_end` | Cursor-only gradient. If omitted, the cursor follows the accent; if only one end is given, the other falls back to the accent. |

**6.3.3 `settings`** (snake_case):

| Key | Values | Purpose |
|---|---|---|
| `icon_roundness` | 0.0–0.5 | Tile corner roundness |
| `icon_scale` | 0.5–1.0 | Art size inside tiles |
| `hover_scale` | 0.5–1.0 | Size of non-selected tiles relative to the selected one |
| `hero_display_style` | `VIGNETTE`, `FULLSCREEN`, `NONE` | Hero treatment |
| `hero_logo_scale`, `hero_folder_logo_scale` | 0.1–1.0 | Logo sizes |
| `hero_gradient_style` | `NONE`, `BLACK_GRADIENT` (live data also has `BLUR_GRADIENT`) | Hero overlay |
| `hero_vignette_size` | 0.3–1.0 | Vignette area |
| `icon_style` | `COLORED`, `ACCENT`, `FLAT` | Cocoon icon rendering |
| `surface_material` | `SOLID`, `GLASS` | Panel material |
| `glass_blur` | 0.0–10.0 | Blur |
| `glass_refraction` | 0.0–1.0 | Refraction strength |
| `glass_highlight` | bool | Bright rim on or off |
| `glass_rim_strength` | 0.0–1.0 | Rim intensity |
| `glass_on_tiles` | bool | Also apply Glass to tiles |
| `glass_tint` | 0.0–1.0 | Surface tint |
| `cursor_style` | `ANIMATED`, `OUTLINED`, `ALTERNATIVE_ANIMATED`, `ALTERNATIVE` | Outline or corner cursor, animated or static |
| `highlight_thickness` | 0.5–1.0 | Selection border |
| `dock_icon_shape` | `CIRCLE`, `SQUIRCLE`, `ROUNDED_SQUARE`, `SQUARE` | Dock app shape |
| `hide_dock_background` | bool | Hide the dock panel |
| `dock_on_top` | bool | Put the dock at the top |
| `corner_hints` | bool | Always show button hints |

**6.3.4 Wallpapers:** `wallpaper_main` (main or bottom display) and `wallpaper_external` (external or top), given as a name or relative path, with or without an extension. Images, GIFs and videos are probed. Without these fields, Cocoon looks for `main`/`bottom` and `external`/`top`.

**6.3.5 Music:** `music_mode` is `TIME`, `PLAYLIST` or `DISABLED`. `music_playlist` is relative paths joined with `||`. `music_time_schedule` is `H:M|path` entries joined with `||` (e.g. `0:0|music/Night.mp3||6:0|music/Morning.mp3||…`). `music_playback_mode` is `IN ORDER` or `SHUFFLE`. `sfx_volume`, `music_volume` and `jingle_volume` are 0.0–1.0. Music pauses while in the background or in a game, and ducks for jingles.

**6.3.6 Sound names** (in `sounds/`, matched by base name): `navigate select back folder_open folder_close launch error notification discord_open discord_close screen_swap grid_zoom_in grid_zoom_out reorder_pickup reorder_place open_edit pop slider_increase slider_decrease saving saving_end retroachievements` (22 names).

**6.3.7 Icon overlays:** `icon_overlays/{platform}/mask.png` (a white shape on transparent; it chooses which parts of the game art are visible) and/or `overlay.png` (a frame or decoration drawn over the art). They are the same size, about 512² or larger, and the platform IDs match the YAML file names. Packs like "Cartricon" (cartridge shapes), "Wiive" and "iisu interpreted" use these to make tiles look like cartridges, discs or console-specific frames.

**6.3.8 Smart-folder assets:** `smart_folders/{type}/icon|hero|logo`, where type is one of `favorites`, `recent`, `most_played`, `unplayed`, `newly_added`, `android_games`, `emulators`, or `by_platform/{platform}/`. Each component falls back independently, so a pack can supply only icons or only heroes.

**6.3.9 `asset_refs`:** `[{ "id": "pack-id", "name": "Pack Name", "category": "icon_overlays|smart_folders|sounds|music", "version": "1.0" }]`. When a theme comes from Silk, Cocoon downloads any missing linked packs.

**Validation tips (wiki):** valid JSON with no comments; test Light, Dark and OLED; test single and dual screen; check contrast and selection visibility; increment `version` on update; make sure every referenced file exists.

### 6.4 Glass

![glass](images/cocoon/03-glass-surface-material.jpg)

`surface_material: GLASS` turns pills, cards and (optionally) tiles into **frosted glass**. It combines a background blur, **refraction** (the content behind is visibly bent at the edges, giving thick-lens edges), a tint, and a **rim highlight**, which is a bright specular edge. The manifest includes a `LiquidGlassDemoActivity`, and the Glass Options screen describes "Fine-tune the **Liquid Glass** surface: blur strength, refraction amount, and the rim highlight", so this is an Apple "Liquid Glass"-style effect. No custom GLSL is shipped as an asset; the 14 `.glsl` files are Media3 video-effect shaders. The glass is therefore implemented in code, most likely as Android RuntimeShader (AGSL) and RenderEffect. The team flags it as experimental and possibly slower ("Glass looks richer but may be slower"). In live Silk themes, 92 of the 96 that set `surface_material` choose GLASS, typically `glass_blur` 10 and refraction 1.

### 6.5 Theme Studio (`/themes/create/`)

- It needs a Discord sign-in through the Silk API (`/studio/access` returns `allowed`, `maintenance`, `user` and `capabilities`).
- The runtime is **Compose Multiplatform for Web**: `ComposeViewport` in a shadow-root canvas, `Cocoon-theme-studio.wasm`, `skiko.wasm` and a Kotlin/Wasm stdlib. It requires WebAssembly and WebGL, autosaves in the browser, and sizes itself as a live **dual-screen preview**.
- **Project types:** Theme (colours, a Light/Dark/OLED/System base, hero style, icon shape and scale, logo size, wallpapers), Icon Overlays, Smart Folders, Sound Effects, Music (schedule or playlist), and Import ZIP to edit an existing project.
- **Export:** Download ZIP (the same structure as 6.2, ready for Import ZIP), or publish to Silk. Publishing capabilities: atomic publishing, protocol v1, up to 5 members, 2,500 files, 50 MB per file, 2 GB total, and uploads in batches of 16 files or 8 MB.

### 6.6 Silk (store) and its API

- **Silk Pod** in the app: a storefront with an awning header and the sections **Popular**, **New**, **Updated**, **Browse** and **Check for updates**. On dual screen you browse on the bottom and see a big preview on top. A detail page shows the name, author, date, version, description, gallery and **Referenced assets** (the linked packs).
- **Web store** at `/themes`: categories Themes, All Assets, Icon Overlays, Smart Folders, Sounds and Music; sorts Popular, New and Updated; submissions after Discord login; **staff approval** before listing; DMCA contact.
- **API** (Cloudflare Worker): `GET /themes` → `{themes:[…]}` and `GET /assets` → `{assets:[…]}`. Other routes in the client include `/auth/login`, `/me`, `/download`, `/preview`, `/gallery`, `/like` and `/studio/access`. Theme item fields: `id, type:"theme", name, author, description, version, dateAdded, dateUpdated, status, featured, downloads, likes, galleryCount, tags[], features[] (colour_scheme|settings|wallpapers|music|smart_folders|sounds|icon_overlays), submitterId, submitterName, previewImage, assetRefs[], themeMode, colorScheme{…}, settings{…}, sfxVolume, musicVolume, jingleVolume, credits, website, hasPendingUpdate, pendingVersion`. Asset items add `category, fileCount, totalSize, previewImageUrl` and `settings` (music packs carry `music_mode` and the playlist or schedule).
- **Catalogue snapshot (today):** 412 themes; 783 packs (372 music, 169 smart folders, 167 sounds, 75 icon overlays). Theme modes: about 136 light, 116 dark, 114 OLED, 43 system. The most popular are **"Iisu interpreted theme"** (106k downloads; its smart-folder pack has 112k), "Cocoonix – Full Screen" (92k), "Wiive" (37k; a Wii-style theme), "Float UI OLED" (31k) and "3DS Dark Reimagined" (23k). The most-downloaded icon-overlay packs are Cocoonix (86k), iisu (57k) and Cartricon (52k). Community demand for iiSU, 3DS and Wii looks is clearly strong.

---

## 7. Platform and emulator definitions (`android/*.yaml`)

### 7.1 Pipeline

```
android/*.yaml ──(tools/yaml_to_json.rb: strict YAML, no duplicate keys, no anchors)──► dict
      └─(tools/platforms.py: validate + expand)──► dist/android.json {format:1, platforms:[…]}
                                                    dist/manifest.json {format:1, version:N, file, size, sha256}
GitHub Actions: check on PR; daily 05:00 UTC publish to orphan branch `catalogue` (version++ only if sha256 changed)
App: bundles a fallback copy (assets/platform_catalogue/, v2, 115 platforms / 921 players);
     "checks for new platforms and players every 6 hours"; users can import their own YAML/JSON ("Custom players").
```

The **folder name is the platform ID**: ROMs go in `<root>/<id>/`, as in `gba/` and `ps2/`. The README credits Daijisho's platform database as the starting point.

### 7.2 Platform fields

| Field | Meaning | Example |
|---|---|---|
| file name | Platform ID (`[a-z0-9-]+`), also the ROM folder name | `gba.yaml` → `gba` |
| `name` (required) | Display name | `Game Boy Advance` |
| `description` | Optional text | `Original Xbox Emulation` |
| `was` | Previous IDs (renames) | `n3ds: was: [3ds]` |
| `idPrefix` | Prefix for generated player IDs (default: the platform ID) | `idPrefix: 3ds` |
| `ignore` | Extensions to ignore when scanning (default: all non-dot files accepted) | `psx: ignore: [bin]` (use the .cue) |
| `regex` | Full accepted-filename regex instead of `ignore` | (unused) |
| `folders` | Folder aliases → `extra.folderAliases` | `windows: [pc, steam]` |
| `cocoon.icon` | Built-in platform icon (83 names in `tools/cocoon.json`) | `gba` |
| `cocoon.folder` | Folder colour name, or a `["#hex","#hex"]` gradient | `wisteria` |
| `scrape.*` | Scraper IDs: `screenscraper` (int), `igdb` (int), `launchbox` (name), `retroachievements` (console id(s) → `retroAchievementsConsoleIds`), `retroachievementsName`, `libretro` (name or list), `thegamesdb`, `arcade`, `arcadeitalia`, `order` | see `gba.yaml` |
| `storefronts` | PC store sources and their tag-file extensions → `extra.pcStorefronts` | `windows.yaml`: steam, local, gog, epic, amazon |
| `retroarch` | Per-platform core overrides (`core: {launch, builds, files, extras, flags, …}`) | `n3ds: citra: {launch: basic}` |
| `players` | Ordered list of emulators (order = preference) | |
| `retired` | Player IDs removed on purpose (so CI accepts the removal) | |
| `extra` | Free-form extra map | |

### 7.3 Player fields (standalone apps)

| Field | Meaning |
|---|---|
| `name` (required) | Display name |
| `id` | Stable ID; default `<prefix>.<package>`; required with `am`; must not start with `custom.` (reserved for user players) |
| `was` | Old IDs |
| `app` | `package/activity` (`.Activity` is shorthand) → `-n` |
| `action` | `view`, `main`, `none` or a raw action → `-a` |
| `category` | `default`, `launcher` or raw (string or list) → `-c` |
| `game` | **How the ROM is sent:** `uri` (content URI as data, implies VIEW), `path` (file path as data), or `{extra: KEY, as: uri\|path}` (an intent extra) |
| `data` | An explicit data URI template (e.g. `file://{file.path}`, `{tags.scummvm_id}`) |
| `type` | MIME type → `-t` (e.g. `application/zip`, `{file.mime}`) |
| `files` | Accepted extensions → `^(.*)\.(?:ext\|…)$` |
| `regex` | An explicit accepted-filename regex |
| `extras` | Extra map; values are strings, or typed `{bool\|int\|long\|uri\|list\|ints: v}` → `--ez/--ei/--el/--eu/--esa/--eia` |
| `flags` | `clear-task`, `clear-top` → `--activity-clear-task/--activity-clear-top` |
| `resumes: no` | → `extra.cantResume` (the emulator cannot resume a suspended game) |
| `am` | Raw `am start` lines instead of `app` and the rest |

**Placeholders:** `{file.path}`, `{file.uri}`, `{file.mime}`, and `{tags.<key>}`, which comes from **tag files**: small text files whose name is the game title and whose content is `[tag] value`, e.g. `Portal 2.steamappid` → `[steamappid] 620`, `.localgameid`, `.dpt` (ScummVM or Vita), `.moonlight`, `.xcloud`. This is how Steam, PC, streaming and Android-app "games" fit into a ROM-folder model.

**Compiled player** (what the app consumes): `{id, name, acceptedFilenameRegex, amStartArguments: "-n pkg/act\n-a …\n-e rom_uri {file.uri}\n--activity-clear-task…", extra?}`. In other words, every player compiles to an `am start` argument template.

### 7.4 RetroArch expansion (`android/retroarch.yaml`)

- `builds`: `ra64` (com.retroarch.aarch64), `ra32` (com.retroarch.ra32) and `ra` (com.retroarch), plus the shared `activity` (RetroActivityFuture).
- `launches`: `standard` (extras ROM, LIBRETRO, CONFIGFILE, IME, DATADIR, APK, SDCARD and EXTERNAL) and `basic` (ROM, LIBRETRO and CONFIGFILE), each with flags.
- `cores`: 155 libretro cores, each with its extensions, plus optional `name`, `id`, `builds` and `launch`.
- In a platform, `- retroarch: [mgba, vba_next, …]` with `builds: [ra64]` expands to one player per (build × core), with ID `gba.ra64.mgba` and name "RetroArch (64 bits) - mgba". `LIBRETRO` resolves to `/data/data/{app}/cores/{core}_libretro_android.so`.

### 7.5 `tools/`

| File | Does |
|---|---|
| `yaml_to_json.rb` | Loads the YAMLs with Psych safely; rejects duplicate keys and anchors or aliases |
| `platforms.py` | Key whitelists (`PLATFORM_KEYS`, `PLAYER_KEYS`, …), `problems()` validation, and `build()`/`expand()` compilation to the JSON above |
| `check.py` | Validation, plus a duplicate player-ID check, the reserved `custom.` prefix, **Java regex compilation** of every pattern (`RegexCheck.java`, because the app uses `java.util.regex`), and a diff against the published catalogue (a vanished player must be listed in `was:` or `retired:`) |
| `build.py` | Writes `android.json` and `manifest.json` (the version increases only when the sha256 changes) |
| `cocoon.json` | Allowed icon names (83) and folder colours (10) |

### 7.6 Relevance to us

- For a **RomM-first** frontend, the platform ID should be **RomM's platform slug** (with Cocoon-style aliases). The scraper-ID block maps naturally onto the metadata IDs RomM already stores (IGDB, ScreenScraper, RetroAchievements, LaunchBox, and others).
- On **Android**, the `amStartArguments` model (component, action, data or extra, typed extras, flags) is the proven way to launch emulators, and the catalogue (about 920 players) is a useful reference, though it is a Cocoon and Daijisho data set, so check its licence before reusing it. On **Windows** we need a different player model: an executable, argument templates and a working directory, as in ES-DE or Playnite.
- The "save rules" idea in section 8.7 (per-emulator save locations and layouts) is exactly what RomM save sync needs on the client side.

---

## 8. Tech stack (surface-level APK inspection)

### 8.1 Identity

Package `rip.moth.cocoonshell`, versionName 3.12, **versionCode 1**, minSdk 24 (Android 7.0), targetSdk and compileSdk 36. Built with AGP 8.13.2, Gradle 8.13 and Kotlin Gradle plugin 2.2.21 (the multiplatform/HMPP tooling metadata is present). Release-shrunk with R8, using shortened resource paths (`res/Bb.ttf`, …) and a baseline profile (`assets/dexopt/baseline.prof`). The app's own updater installs that profile; see the 3.1 "optimisation profile".

### 8.2 UI framework

**Kotlin and Jetpack Compose** for everything: compose-ui, foundation and animation 1.11.0, material3 1.4.0, material-icons-extended, navigation-compose 2.8.4, lifecycle-viewmodel-compose, plus `org.jetbrains.compose.ui:ui-backhandler` 1.9.1 (a Compose *Multiplatform* artifact). Each Settings page is its own Compose `Activity`. No Flutter, Unity, Godot or React Native. Together with the Wasm Theme Studio, this points to a **Kotlin Multiplatform UI core** shared between Android and the web, which fits the stated plans for Linux and Windows builds.

### 8.3 Notable libraries (by name)

| Area | Libraries |
|---|---|
| Persistence | Room 2.8.4 (SQLite), DataStore Preferences 1.1.1 |
| Background | WorkManager 2.11.2, foreground services, startup |
| Networking | Ktor client (CIO engine), OkHttp, kotlinx-coroutines 1.10.2 |
| Media | Media3 / ExoPlayer (from its GLSL effect shaders) for video wallpapers and trailers; androidx.media 1.6.0 |
| Animation | Compose animation, **androidx.dynamicanimation** (physics springs), graphics-path |
| Displays | androidx.window 1.5.0 (window extensions and sidecar) |
| Social | **Discord Social SDK** (`libdiscord_partner_sdk.so`, `libdiscord_social_sdk.so`; Rich Presence, friends, auth activity), **JavaSteam** (`in.dragonbra.javasteam` protobufs; Steam friends, chat and achievements) with BouncyCastle |
| RetroAchievements | An RA Web API client (bundled `mock/v1/*.json` responses for GetGame, GetUserProfile and similar) |
| Misc | Emoji2, Custom Tabs (browser), ExifInterface, DocumentFile (SAF), PublicSuffixDatabase (OkHttp), protobuf |

### 8.4 Manifest highlights

- `MainActivity`: **MAIN + LAUNCHER + HOME + DEFAULT**, so Cocoon can be the device's home app. `singleTask`; it also handles `INSTALL_SHORTCUT` and `CONFIRM_PIN_SHORTCUT`.
- `ExternalDisplayActivity`: **`SECONDARY_HOME`**, which makes it the home screen on the second display. This is how the dual-screen mode works: two activities, one per display.
- Settings activities: Settings, Glass Options, **Liquid Glass Demo**, App Icon Style, Dock Style, Hero Settings, Now Playing Settings, Game Sessions, Grid Settings, **Animation Style**, Language, Sounds, Scraper, Wallpaper, Theme Picker, Manage presets, Silk Pod, Log Pod, Picnic Pod, **Amber Pod (disabled)**, ES-DE Migration, First Time Setup (OnboardingV2).
- Services: **Cocoon Keyboard** (a custom IME, controller-friendly), `FlutterkeyOverlayService` (an overlay virtual mouse and keys), `DiscordPresenceService`, `EnhancedTrackingShadowService` ("Opt-in enhanced access: observes explicitly launched emulator tasks to pause, resume and finish game tracking"), `CocoonNotificationListenerService`, `AmberDownloadService` (disabled), and `SelfInstallResultReceiver` (the self-updater).
- `HiveAuthCallbackActivity` (disabled): an app link `https://hive.cocoon-shell.com/device/callback/android/`.
- Permissions of note: `MANAGE_EXTERNAL_STORAGE`, `PACKAGE_USAGE_STATS` (session tracking), `SYSTEM_ALERT_WINDOW`, `BIND_APPWIDGET`, `REQUEST_INSTALL_PACKAGES` and `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, `KILL_BACKGROUND_PROCESSES`, `REORDER_TASKS`, `WRITE_SETTINGS`, `ACCESS_NOTIFICATION_POLICY`, `RECORD_AUDIO` with a microphone foreground service (probably for the Discord SDK), and `BLUETOOTH_CONNECT`. `largeHeap="true"`.

### 8.5 What the 218 MB is

| Category | Compressed | Share | Notes |
|---|---:|---:|---|
| Background music (14 OGG, 1.5–3 min each) | 64.4 MB | 29.5% | Built-in music |
| Images (PNG, WebP, JPG; about 445 files) | 44.1 MB | 20.2% | Pod heroes and previews, 4K backgrounds (up to 7680×4320), icon density sets |
| Discord native SDKs (4 ABIs) | 34.7 MB | 15.9% | arm64, armv7, x86, x86_64 all shipped |
| Default animated wallpapers (18 MP4) | 21.6 MB | 9.9% | light, dark and OLED × 60/30/10 fps × full and compact |
| Fonts (stored uncompressed) | 16.0 MB | 7.3% | 15 MB is Material Symbols Rounded; Nunito is 8 × 130 KB |
| DEX bytecode (7 files) | 14.5 MB | 6.7% | 37.9 MB uncompressed |
| Other MP4 (3) | 11.8 MB | 5.4% | Probably onboarding or Pod videos |
| Other native libraries | 4.7 MB | 2.2% | libc++_shared, androidx graphics-path, datastore |
| Sound effects (about 103 OGG) | 2.4 MB | 1.1% | Several built-in SFX sets |
| Everything else | 4.0 MB | 1.8% | resources.arsc, XML, protos, JSON (5.6 MB uncompressed MAME alias table), BouncyCastle tables |

So about 75% is media plus one native SDK. A Rust frontend could be far smaller by downloading music and wallpapers on demand and shipping one ABI per build.

### 8.6 Notable bundled non-code assets

- `assets/platform_catalogue/` holds the fallback `android.json` (v2), `manifest.json` and `retroarch.yaml`.
- `res/xX.json` is a 5.6 MB **MAME `listxml`-derived alias table** (`{rom, title, aliases, parentRom, platformFamilies}`; MAME 0.287) used for "smarter arcade name mapping".
- `assets/heroes/compact/*hero.png` are hero images for Pods: Log, Picnic, Silk, Settings, plus unreleased **Flutter(key)** and **Leaflet**.
- `assets/settings_previews/*.webp` are preview images used in Settings.
- `assets/amber/save_rules.yaml` is described in 8.7.

### 8.7 Unreleased or in-progress features seen in 3.12 (most relevant to us)

- **Amber Pod (RomM client).** From the string resources: "Sign in to RomM", "Enter the address of your RomM server. You'll approve the sign-in in your browser.", "Open the browser and approve this device, or scan the code with a phone", "Search your RomM library", "Shows the game Amber is downloading from your RomM server", "**Get a game's save from RomM before it launches and send it back after you play**", "Can't reach your RomM server. Showing the last copy of your library.", and "**That RomM server is too old for Amber. Update it to 5.5 or newer.**" That is a device-code-style login, an offline cache, downloads, and save sync around sessions.
- **`save_rules.yaml`** is a declarative map of **where each Android emulator keeps saves**, written for a save library called "Sigil". It contains `folders`, a `platforms` mapping from Cocoon IDs to Sigil names, and `emulators` entries: `name`, `apps` (packages), `like` (inherit from another entry), `layout` (one name or one per platform; RetroArch uses `core`), `find` (`folders`, `retroarch` (read retroarch.cfg), or `beside_rom`), `roots` (with `at` and `has` evidence files), `fresh` (`create` or `wait`), `pick` (`first` or `newest`), `settings` (the emulator's ini keys that must hold), `profile`, and `checked`. RetroArch entries list cores whose saves are plain `.srm` and cores that are excluded. Covered emulators: RetroArch, Azahar, Lime3DS, Thread3D, Citra (and MMJ), Mandarine, Borked3DS, Dolphin, PPSSPP, AetherSX2, ARMSX2, PCSX2, melonDS, Eden, Citron, Sudachi, Yuzu, Vita3K, M64Plus FZ and Flycast. **This is a very useful model for our own RomM save-sync client.**
- **Hive** is a Cocoon account and cloud service ("Connect this device to Hive"); the RA "verifier" strings suggest shared data.
- **Flutterkey** (overlay mouse, touch and keys with speed presets), **Leaflet** (a browser Pod: "Search DuckDuckGo or type URL"), and the **Cocoon Keyboard** IME.

---

## 9. Update mechanism (`updates.json`)

```json
{ "schema": 1,
  "releases": [
    { "version": "3.12",
      "apk": "https://github.com/inssekt/CocoonFE/releases/download/beta-3.12/cocoon-312.apk",
      "size": 218509596,
      "sha256": "dc2d5fb822d6…bd18",
      "minSdk": 24,
      "rollout": 100,
      "banner": "https://raw.githubusercontent.com/KansoMirai/CocoonFE/main/banners/au-3-12.png",
      "description": "Read the patch notes [here](…/releases/tag/beta-3.12)" },
    { "version": "3.11", "apk": "…/cocon-311.apk", "size": 217774019, "sha256": "e460…7387", "description": "…" } ] }
```

- `schema`: the format version. `releases`: newest first.
- Per release: `version` (display version; the APK's versionCode is always 1, so this string is the real comparison key), `apk` URL, `size` and `sha256` (integrity check before install), `minSdk` (skip on older Android), **`rollout`** (0–100, a percentage for a staged rollout; the client presumably buckets itself, for example with a stable hash of a device ID), **`banner`** (an image shown in the update prompt; `au-3-12.png` is 3240×1080, a "what's new" banner), and `description` (Markdown).
- Flow (3.1): Cocoon fetches this file, shows the banner and notes, downloads and verifies the APK, installs it itself (`REQUEST_INSTALL_PACKAGES` and `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, `SelfInstallResultReceiver`), and installs its baseline profile at the same time. If you sideload an APK, it offers an "optimisation patch" (a reinstall with the profile). The 3.11 entry predates `minSdk`, `rollout` and `banner`, so those fields are optional.
- For our app: on Windows the same manifest idea works (an MSIX or installer URL plus a hash and rollout). On Android we would copy this pattern rather than rely on a store.

---

## 10. Implications for the Rust frontend

What to take as **patterns** (common to launchers, safe to adopt in an original design):
- A **hero plus grid** split that adapts to dual-screen, single-screen and docked TV layouts, with **zoom levels** that change the row count (1–5) and **one-row variants**.
- A **free-form grid** with multi-cell tiles, widgets, folders and smart folders; Page Mode vs continuous scrolling.
- **Spring-based motion**: about 150 ms cursor steps, springs with ζ ≈ 0.75 for layout moves, crossfaded hero art, and a growing focused tile.
- A **modular theme** made of colour tokens, display settings, a material (solid or glass), wallpapers, SFX, music, per-platform icon masks and overlays, and smart-folder art, combinable from several packs.
- **Declarative platform and player catalogue** files updated out-of-band from app releases.
- A **save-rules file** for client-side save sync with RomM.

What to make **our own** (Cocoon's identity): the slanted-tile wallpaper pattern, the folder-with-tab tile shape and the named colour palette, the Grub and critter mascots, Nunito plus a 3DS-like playful finish, the exact pill and badge compositions, the Pod names, and the Silk storefront look.

Engine notes for Rust (to discuss with the user): to get Cocoon-class visuals we need GPU rendering with rounded rects, gradients, shadows, **backdrop blur and refraction shaders** (Glass), video wallpapers, and spring animations. That points toward a wgpu-based renderer (custom or Slint, iced or egui with custom shaders, or Bevy UI) rather than native widgets. Android needs: a HOME and SECONDARY_HOME activity (a JNI shim), `am start`-style intent launching, SAF and `MANAGE_EXTERNAL_STORAGE`, and UsageStats for session tracking. Windows needs process launching, multi-monitor handling and gamepad input (XInput or SDL).

---

## 11. Questions for the user

1. **Which home layout is the target?** Cocoon's free-form grid with widgets and multi-cell tiles (powerful, but a lot of work), iiSU's style (see the other report), or a simpler fixed grid plus one-row modes? Which one-row styles do you want: Standard, Carousel, Cover Flow, Docket (XMB)?
2. **Dual-screen first or single-screen first?** Windows plus Android phones and handhelds suggests single-screen and TV first. Do you also want the dual-screen hero/grid split (AYN Thor, RG DS) and external-display docking in v1?
3. **Page Mode, zoom levels and per-zoom layouts:** worth it, or a fixed row count per device class?
4. **Widgets:** which ones, if any (clock, recently played, playtime, RetroAchievements, music)? Native Android widgets are out of reach for a non-Android-native UI; is that acceptable?
5. **Theme system:** should we define our own `theme.json`-like format? And do you want **compatibility with Cocoon themes and asset packs** (icon overlays and smart-folder art are popular and simple formats), or a clean break?
6. **Glass material:** is a blur, refraction and rim "liquid glass" look a must-have? It drives the renderer choice and has performance costs on low-end handhelds.
7. **Motion character:** match Cocoon's snappy, slightly bouncy springs, or something calmer or more dramatic? Do you want an "animation speed" and "reduce motion" setting from day one?
8. **Store or community:** do we want a Silk-like theme store (needs a backend, moderation and auth) or only local ZIP import?
9. **Game info screen:** which tabs: Info (RomM metadata, HowLongToBeat), Media, Achievements (RetroAchievements through RomM), Activity (local playtime)? Should playtime sync back to RomM?
10. **Emulator catalogue:** build our own YAML catalogue keyed by RomM platform slugs (with Android intent and Windows command-line players), or reuse or derive from Daijisho/Cocoon data (check licences)?
11. **Save sync:** Cocoon's Amber plans pull-before-launch and push-after-play via RomM 5.5+ with per-emulator save rules. Do you want the same, and which emulators matter most to you?
12. **Social integrations** (Discord presence, Steam friends, notifications): in scope, or out?

---

## Appendix: paths

- Repo: `/home/user/kansomirai/cocoonfe`
- Reference images: `/home/user/research/images/cocoon/01…08-*.jpg`
- Working files (temporary, scratchpad): the APK and its extracted non-code assets in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/downloads/cocoon/`; website pages, wiki text, Silk JSON and news videos in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/downloads/web/`; frames and contact sheets in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/frames/cocoon/`; helper scripts in `/tmp/claude-0/-home-user/fe0fcdf0-a821-5ee4-bdc9-e08b75b67a90/scratchpad/scripts/`.
