# 9. Roadmap

## 9.1 Milestones

Each milestone ends with a build the owner tests on real devices and a tagged release. A milestone does not grow mid-way. New ideas go to a later one.

| # | Name | Scope | Done when |
|---|---|---|---|
| **M1** | Core slice | On **Windows and Android**: QR pairing, the library mirror, a basic shell with Home, Library, game page and Downloads, file-by-file downloads, RetroArch launching, session tracking, RetroArch save (SRAM) sync on the RomM 5.4 path with vault, ledger and conflict prompt, play-session upload, controller navigation | The scenario in §9.2 passes on the owner's devices |
| **M2** | Look and feel | The hybrid Home (grid, zoom, Page Mode, folders, v1 widgets, edit mode), glass and motion systems, RommDeck's default light and dark theme, every library layout (platforms: grid, showcase, XMB; games: grid, carousel, rows, list), game page tabs, the onboarding wizard, UI sounds, search with the on-screen keyboard, performance mode | The UI matches [05](05-ui.md) at 60 fps on the owner's slowest handheld |
| **M3** | Multiple displays | `rd-display`: profiles, roles, swap, launch targets, during-play content. Android dual-screen handhelds and external displays; Windows, macOS and Linux multi-monitor; emulator window placement; macOS build in CI. | The [06 test matrix](06-multi-display.md#69-test-matrix) passes |
| **M4** | Sync breadth | Save states on 5.4 and 5.5; the 5.5 channel/snapshot path; standalone emulators through sigil (for example DuckStation, PPSSPP, AetherSX2/NetherSX2, Dolphin, melonDS, Azahar, PCSX2); favourites, collections and properties with offline intents; pulling other devices' play sessions; now-playing presence; settings sync; the Sync center and save history; BIOS from RomM | Two devices stay in sync across every listed emulator, including conflicts and offline play |
| **M5** | Themes and overlays | Theme packs: format, import/export, mixing, live preview. The layered overlay renderer, its cache and the editor; built-in presets; theme and overlay file sync | A theme and an overlay made on one device appear on another |
| **M6** | Extras | RetroAchievements (tab, badges, progress from RomM), extra artwork sources (SteamGridDB, ScreenScraper, iiDB), the music player, Android home-screen replacement with an apps drawer, RomM "send to device" | Each feature's acceptance list |
| **M7** | Emulator setup | Managed emulator setup ([04 §4.9](04-emulators-launching.md#49-managed-emulator-setup-planned-m7)): an onboarding step and Settings → Emulators set up the recommended player for each platform in the library from official sources; managed desktop installs with a RommDeck-written config and cores; Android through the system installer or store pages; updates offered | On a clean Windows PC and a clean Android device, a new user pairs and plays a SNES and a PlayStation game without installing anything by hand |
| **M8** | Discovery | [10](10-discovery.md): one tile per game (sibling groups, region order, release filters for betas, hacks and the like); sorts by ratings, popularity, length and play history; a controller-driven filter panel and saved views; suggestion rows worked out on the device from play history ("Because you played …", "Highly rated on …", "Couch co-op", "Hidden gems"); a Discover page, Home widgets and "More like this" | [10 §10.7](10-discovery.md#107-done-when-m8): on the owner's full-set library, one tile per game and sub-100 ms sorts and filters on the AYN Thor, with suggestion rows that respond to play |
| Later | | Embedded libretro (Android and desktop), iOS, a Google Play build (SAF storage mode), F-Droid, Linux packaging, several servers or accounts, translations | |

Out of scope for v1 (proposal P9): social features (Discord or Steam friends, messaging), a hosted theme store, netplay, and streaming music or video from RomM.

## 9.2 Milestone 1 in detail

### Work items, in order

1. **Scaffold.**
   - Repository layout: `core/` (Rust workspace), `app/` (Flutter), `data/` (catalog and device table), `testbed/`, `docs/`, `tools/`.
   - Crate stubs, the Flutter app for Android and Windows, the flutter_rust_bridge code-generation pipeline, and the CI jobs `core`, `flutter`, `android` and `windows`.
2. **Testbed.** Docker Compose files for RomM **5.4.1** and **5.5.0-beta**, with a seed script that loads only legally redistributable test games (homebrew and public-domain titles, with their sources listed). It runs locally and in CI.
3. **Database v1.** Tables: server, platform, game, game_file, game_user, collection, install, download, player, session, save_version, sync_ledger, pending_conflict, play_session_outbox, settings. Forward-only migrations.
4. **`rd-romm`:**
   - heartbeat and capabilities;
   - the device flow, token storage in the keystore, `users/me`;
   - platforms, ROMs (ID index plus hydrate), identifiers, collections, firmware list;
   - file download with Range;
   - saves: negotiate, upload, download, `downloaded`, sync-session completion;
   - play sessions.
5. **`rd-library` and `rd-media`:** first sync, delta refresh with the removal safety rules, thumbnails and placeholders.
6. **`rd-download`:** the persistent queue, per-file resume, verification, `.m3u` generation, zip extraction when the player needs it.
7. **`rd-emu`:**
   - a catalog loader with a first set of RetroArch entries (NES, SNES, Game Boy, GBC, GBA, Genesis/Mega Drive, PlayStation);
   - detection (Windows paths, Android packages) and `retroarch.cfg` parsing;
   - launching (Windows process inside a Job Object; Android intent through Kotlin);
   - session tracking and recovery.
8. **`rd-sync`:**
   - the hasher and vault;
   - the ledger and decision function, with tests for every row of the decision table;
   - the 5.4 strategy for SRAM saves;
   - conflict records and the play-session outbox.
9. **Input:** the `rd-input` hub, Kotlin capture on Android, SDL3 on Windows, and spatial navigation in Dart.
10. **Flutter UI (functional, not yet polished):**
    - the shell (status bar, tab bar, hints) and pairing screens;
    - a fixed Home: Continue playing, platform folders, recently played;
    - Library: platforms grid, then a games grid or list;
    - the game page: Info and a basic Saves tab;
    - Downloads, and Settings (server, library folder, emulators with the RetroArch check);
    - the conflict dialog and notifications.
11. **Device round.** The owner tests on a Windows PC, the dual-screen handheld (as a single screen for now), the single-screen handheld and a phone. Fixes follow, then the `v0.1.0` tag.

### Acceptance scenario

1. Fresh install on Windows. Pair by scanning the QR code with a phone. A 1,000-game library is browsable within a minute, and stays browsable with the network off.
2. Download a SNES game, launch it in RetroArch, save in the game, quit. In RomM's web UI the save appears in the `autosave` slot with emulator `snes9x`.
3. On the Android handheld: pair, download the same game and launch it. The PC's save arrives before the game starts. Play, save, quit. The save uploads.
4. Back on the PC, launch again: the handheld's save arrives.
5. Play offline on both devices, then reconnect. A conflict prompt appears. *Keep mine*, *Use theirs* and *Keep both* each behave as specified in [03](03-save-sync.md#311-conflicts), and every version is still in the vault.
6. Force-stop RommDeck on Android while a game runs. On the next start the session is recovered and its save uploads.
7. A multi-disc PlayStation game downloads with an `.m3u` and launches.
8. Everything above works with only a controller, and with only touch or mouse.

## 9.3 Testing

- **Unit tests:**
  - decision tables (sync, display roles, launch targets, player selection);
  - the content hash against hashes the server computed;
  - the `retroarch.cfg` parser;
  - catalog and theme validation.
- **Integration tests** (Rust, against the Dockerised RomM 5.4.1 and 5.5 servers):
  - pairing, with the test approving through an admin session;
  - first and delta library sync, including removals;
  - downloads interrupted and resumed;
  - save sync with two simulated devices, covering every decision-table row and every conflict choice.
- **Flutter tests:** widget and golden tests for the shell, tiles and dialogs, plus focus-navigation tests.
- **Device checklists** per milestone in `docs/testing/`, run by the owner.
- **Test content rule:** only legally redistributable games in the testbed and CI. Never commercial ROMs.

## 9.4 Risks

| Risk | Mitigation |
|---|---|
| Flutter's desktop multi-window support is immature | One engine per window through a plugin, with a spike during M2 before M3 depends on it. Custom runner code as a last resort. |
| Android controller focus across two activities is fiddly | An early M3 spike on the owner's dual-screen handheld; device-table quirks; no accessibility service |
| RetroArch's Android save folder may be unreadable | The guided setup (proposal P11); Shizuku support as a later option |
| The RomM API changes between 5.4, 5.5 and later | DTOs generated per version, fixture tests, and both servers in CI |
| RomM 5.4 has weak state sync | A client-side ledger and conflict handling; recommend 5.5 when it is stable |
| Settings sync storage is unverified (`ui_settings`, WebDAV) | Verify in M4; fall back to export/import of the setup |
| Glass and blur are slow on low-end handhelds | Performance mode and a first-run benchmark |
| Building sigil (C, CMake) for Android and Windows from Cargo | A spike at the start of M4 |
| Built-in overlay presets need original art | Procedural layers (shapes, gloss, shadow) cover much of it; the owner may commission art; community packs later |
| Scope creep | Fixed milestone scopes with acceptance criteria; the P9 exclusions |
| Name and trademark | A check before any public release |
| Android developer verification for sideloaded apps | The owner registers as a verified developer before the first public release |

## 9.5 Answered questions

All answered on 2026-11-30, together with the [approved proposals](README.md#approved-proposals) P1–P12:

1. **Primary dual-screen test device:** the **AYN Thor**. It is the first device-table entry: the bottom 3.92" touch panel is Control and the top 6" 120 Hz panel is Companion.
2. **Games on dual-screen handhelds open on the Companion (larger) screen by default:** yes.
3. **Games the server marks as missing from its file system are hidden:** yes.
4. **Regional versions (RomM "siblings") are grouped into one tile:** not in v1; a setting later. Planned for M8 as a setting, on by default ([10 §10.2](10-discovery.md#102-one-game-one-tile)).
5. **RommDeck changes a game's RomM status automatically:** no.
6. **App icon and branding:** a placeholder until M2.

## 9.6 Milestone 2 in detail

M2 turns the functional M1 interface into the one [05](05-ui.md) describes, and closes the M1 simplifications listed in [05 §5.11](05-ui.md#511-milestone-1-simplifications). Out of scope, because later milestones own them: the Displays onboarding step and screen roles (M3), settings and layout sync across devices (M4), cover overlay presets and themes as packs (M5), and app shortcut tiles for the home-screen mode (M6). Layouts and preferences are stored locally in M2, in a form M4 can sync.

### Work items, in order

1. **Visual direction (owner decision).** The owner picks from a style board of RommDeck-original directions: light and dark palettes, the accent and focus gradients, an SIL Open Font License font pairing, an open-licence icon set and the tile shape. The choice becomes RommDeck's default theme.
2. **Tokens and preferences.**
   - `rd-theme` holds the token set of [07 §7.2](07-themes-overlays.md#72-design-tokens), with RommDeck's default theme as data (light and dark), exposed through the bridge.
   - UI preferences persist: light/dark/system, accent, motion speed, reduce motion, performance mode, button hints, Nintendo layout, per-page layouts.
   - Dart builds its theme from the tokens only; no colour or size is hard-coded in widgets.
3. **Glass, motion and focus.**
   - The glass material: backdrop blur plus a fragment shader for edge refraction and the rim highlight; solid translucent panels in performance mode.
   - The motion tokens and springs of [05 §5.8](05-ui.md#58-motion), the global speed setting, and reduce motion following the OS.
   - Focus visuals: scale to 1.08 on `spring.snappy` with the glow, drawn in a layer above neighbours so the layout never moves.
   - Performance mode: a short first-run benchmark suggests it, and it switches on when frame times stay over budget.
4. **The shell.**
   - The status bar in full: avatar, sync and download indicators, the focus pill, notifications, clock, battery and network.
   - The tab bar on a spring; contextual button hints with glyphs for the detected controller and the Nintendo layout swap.
   - The **LT** Activity panel, the **RT** Quick Settings panel, the **Start** main menu, and the **Select** quick menu for the current page.
5. **Home.**
   - A Rust layout model: cells, tiles (game, folder, widget) and sizes, rows from the zoom level per size class, continuous or Page Mode scrolling, the first-run layout of [05 §5.2](05-ui.md#52-home). Edit operations (move, resize, add, remove, with neighbours moving aside, and undo) are pure functions with table-driven tests. Stored in SQLite.
   - Smart folders: Favorites, Continue playing, Recently added on RomM, Installed, Never played; RomM collections as folders.
   - v1 widgets: Continue playing, Recently played, Downloads, Sync status, Clock, RomM stats.
   - The Dart grid with the hero art layer (crossfade and slow drift), tile badges, and edit mode.
6. **Library pages.**
   - Platforms: grid, showcase carousel and XMB list, with collections and smart folders as a section.
   - Games: grid, carousel (3D tilt and optional disc spin), rows and list with a details pane; the layout remembered per platform.
   - Sort, filter and layout live in the **Select** quick menu, since **X** on a game opens that game's options menu (this settles the §5.11 conflict; 05 §5.3 is updated to match).
   - Letter jumps with L3/R3, and the background crossfade to the focused game's art.
7. **The game page.** Hero header (art, logo or title, platform, year, play time on this device and RomM's total where the server reports it), the primary action, and tabs on Cocoon-style chips: Info, Saves (history with restore, pin and export), Activity (sessions and a weekly graph) and Media.
8. **Search.** Instant local search over the mirror with filters, RommDeck's own controller-friendly on-screen keyboard, and the physical keyboard or system IME when present.
9. **Onboarding.** The wizard of [05 §5.5](05-ui.md#onboarding), steps 1–5 and 7 (step 6, Displays, arrives with M3), each revisitable from Settings. Step 5 includes the Android check that RetroArch keeps saves in shared storage (P11).
10. **Sounds.** The event set of [07 §7.2](07-themes-overlays.md#72-design-tokens) with RommDeck's own sounds (made for RommDeck, or CC0), low-latency playback, a volume setting, and off by default on the first run's quiet hours.
11. **Bridge gaps from M1** ([05 §5.11](05-ui.md#511-milestone-1-simplifications)): the "waiting to upload" sync state, collections, the letter index, sort direction, download reorder, the library-root picker, save restore and pin, device rename, battery and network status, and `pair_cancel`.
12. **Performance, accessibility and strings.**
    - Pre-sized thumbnails decoded at their target size, a capped image cache, prefetching, dominant-colour placeholders.
    - Every string in ARB files; semantics labels; text scaling; a high-contrast variant.
    - Frame-time measurement built in (a debug overlay and a log line per page), used for the acceptance numbers.
13. **Device round.** The owner tests on the AYN Thor, the phone and the Windows PC. Fixes follow, then the `v0.2.0` tag.

### Acceptance

- Every page and layout above works with the controller alone, and with touch or mouse alone.
- Home edit mode: move, resize, add and remove tiles, undo, and the layout survives a restart; zoom levels and Page Mode work.
- 60 fps (frame times under 16.7 ms at the 99th percentile) while scrolling Home and each library layout on the owner's slowest Android device, with glass on; performance mode turns on by itself when a device cannot keep up.
- Home is interactive within 2 seconds of a cold start with a cached library on the Thor.
- Light and dark modes, reduce motion and the global speed setting apply everywhere.
- A fresh install goes through onboarding to a populated Home without a manual step outside RommDeck (Android permissions excepted).
