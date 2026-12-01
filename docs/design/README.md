# RommDeck design

**Status:** approved by the owner on 2026-11-30, including every proposal below and the proposed answers to the roadmap's open questions. Milestone 1 is in progress.

RommDeck is an emulation frontend for people who keep their game library on a [RomM](https://github.com/rommapp/romm) server. Its core is Rust and its UI is Flutter. It runs on Windows and Android first, then macOS, Linux and iOS. It treats RomM as *the* library and keeps saves, save states, play time, favorites and settings in sync across every device you play on. It is designed from the start for two or more screens, on any OS.

This folder is the design. Each document stands on its own. This page summarises it, lists the decisions made so far, and lists the decisions proposed in the design that still need the owner's confirmation.

## Documents

| # | Document | What it covers |
|---|---|---|
| 1 | [Architecture](01-architecture.md) | Process and thread model, Rust crates, the Rust↔Flutter bridge, storage, platform glue |
| 2 | [RomM and the library](02-romm-library.md) | Pairing, capability detection, the local mirror of the RomM catalog, installs and downloads, media, search, offline |
| 3 | [Save and state sync](03-save-sync.md) | Save vault, ledger, hashing, the RomM 5.4 and 5.5 sync paths, the decision table, conflicts, play time, other synced data |
| 4 | [Emulators and launching](04-emulators-launching.md) | Emulator catalog format, player selection, launch pipeline, session tracking, BIOS |
| 5 | [User interface](05-ui.md) | Shell, home screen, library pages, game page, onboarding, input and focus, visual and motion systems, performance |
| 6 | [Multiple displays](06-multi-display.md) | Screen roles, profiles, swap, launch targets, input routing, per-OS implementation |
| 7 | [Themes and overlays](07-themes-overlays.md) | Theme pack format, design tokens, the layered cover-overlay system and editor |
| 8 | [Platform notes](08-platforms.md) | Android, Windows, macOS, Linux, iOS specifics |
| 9 | [Roadmap](09-roadmap.md) | Milestones with acceptance criteria, the detailed Milestone 1 plan, testing, risks, open questions |
| 10 | [Discovery](10-discovery.md) | Finding something to play in a huge library: one tile per game, sorts and filters, saved views, suggestions from play history (M8) |

## Principles

1. **RomM is the library.** Every game shown is a RomM game. A file on the device is an *install* of a RomM game, never a separate library.
2. **Never lose a save.** Back up before every overwrite, keep a local version history, and ask the user only when both sides really changed.
3. **Rust owns correctness, Flutter owns pixels.** Sync, storage, downloads, launching and the display model live in Rust and are unit-tested. Dart code draws and animates; it holds no business rules.
4. **Every screen is a surface with a role.** One app, one state, any number of displays. A swap is a state change, not a window shuffle.
5. **Data over code.** Emulators, save locations, themes and overlays are data files that can be updated without a new release.
6. **Controller first, touch and mouse complete.** Every action is reachable with a gamepad. Nothing *needs* a gamepad.
7. **Small, finished milestones.** The reference apps show how scope can sprawl (Argosy grew music, social and streaming features). Each milestone ships something complete and stops there.

## Decisions made (by the owner)

| Area | Decision |
|---|---|
| Name | RommDeck. Check for confusion with "Steam Deck" before a public release. |
| Stack | Rust core, Flutter UI over flutter_rust_bridge, small Kotlin/Swift glue |
| Licence | GPL-3.0. Code from GPL-3.0 projects (Argosy, NeoStation) may be reused with attribution. |
| Platforms | Windows and Android first. macOS, Linux and iOS later. |
| Distribution | GitHub releases, Obtainium and F-Droid first. Store builds later. |
| Library | RomM is the library: a mirrored catalog, with local files only as installs |
| Emulation | External emulators first. Embedded libretro later. |
| Emulator setup | Later (M7): RommDeck downloads and sets up emulators on first launch, so a non-technical user can sign in and play. Until then it uses the emulators already installed. |
| Discovery | Its own milestone (M8): make a full-set library easy to browse, with one tile per game, sorting and filtering by ratings and features, and suggestions based on past play and on well-rated games |
| Sync scope | Saves, save states, play time, favorites, collections, ratings and status, app settings, themes and layouts |
| Server | The owner runs RomM 5.4 and will move to 5.5 when it is stable. Both sync paths are built. |
| Conflicts | Sync automatically when only one side changed. On a true conflict, ask: Keep mine, Use theirs, or Keep both. Always back up first. |
| Home screen | iiSU-style frame (status bar, LB/RB tab bar, button hints) around a Cocoon-style editable grid of tiles, folders and widgets |
| Library pages | Use the other apps' layouts: big-card carousel, rows of carousels, grid, XMB-style list, tabbed game info |
| Default look | Bright, glassy, springy. Light and dark modes. |
| Themes | Look plus layout parameters, mix and match. No free-form layouts. |
| Overlays | A layered editor: any number of layers, text, effects, per-platform presets, per-game overrides |
| Multi-display | Screen roles (Control, Companion, Game, Off). v1 covers dual-screen Android handhelds, Android with a TV, and multi-monitor Windows, macOS and Linux. |
| Extras wanted | RetroAchievements, extra artwork sources, music and UI sounds, Android home-screen replacement |
| Milestone 1 | An end-to-end slice on Windows and Android: QR pairing, mirror, browse, download, RetroArch launch, save sync |
| Workflow | Claude writes the code in milestones. The owner reviews and tests on real devices. |

## Approved proposals

The design proposed these choices, and the owner approved all of them on 2026-11-30. They are now decisions. Each links to its reasoning.

| ID | Proposal | Where |
|---|---|---|
| P1 | One RomM server and one user per install in v1. The schema allows several later. | [02](02-romm-library.md#21-servers-and-accounts) |
| P2 | Android minimum is **Android 10 (API 29)**. That is the floor for the second-screen activity model and for Flutter's Impeller renderer on Android. | [08](08-platforms.md#android) |
| P3 | Download multi-file games **file by file** (resumable per file, keeps the server's folder layout). Only extract archives when the chosen emulator cannot read them. | [02](02-romm-library.md#26-downloads) |
| P4 | Label RetroArch saves with the **libretro core id** (`snes9x`, `mgba`), the same names RomM's web player and RetroArch cloud sync use. Saves then move between RommDeck, RomM's browser player and stock RetroArch. Standalone emulators use the catalog's emulator id. | [03](03-save-sync.md#34-identity-and-naming) |
| P5 | A save changed outside RommDeck (for example by playing in RetroArch directly) is **adopted** as a new local version, not overwritten. The vault keeps the previous version. | [03](03-save-sync.md#36-the-save-vault) |
| P6 | Sync app settings through a `rommdeck` key inside RomM's per-user `ui_settings`. Sync theme and overlay files through RomM's WebDAV `config/` area. Both must be verified on 5.4. | [03](03-save-sync.md#317-app-settings-themes-and-layouts) |
| P7 | All gamepad input goes through one **input hub in Rust**: SDL3 on desktop, captured in Kotlin on Android. The hub routes it to whichever screen holds Control. | [05](05-ui.md#56-input-and-focus) |
| P8 | Seed the emulator catalog from GPL-compatible sources (NeoStation, Argosy) and our own work. Do not copy the Cocoon, iiSU or Daijisho data sets. | [04](04-emulators-launching.md#46-where-the-catalog-data-comes-from) |
| P9 | **Out of scope for v1:** social features (Discord/Steam friends), a theme store server, embedded emulation, iOS, a Google Play build, netplay. | [09](09-roadmap.md#91-milestones) |
| P10 | Tabs: **Home, Library, Downloads, Settings.** Achievements is added with RetroAchievements, and search opens from any page. | [05](05-ui.md#51-the-shell) |
| P11 | RetroArch on Android: the setup wizard checks that RetroArch keeps saves in shared storage, and guides the user to move them there if not. Android blocks other apps from reading `Android/data`. | [04](04-emulators-launching.md#44-android-launching) |
| P12 | Use the official Flutter multi-window API on desktop once it is stable. Until then, use one Flutter engine per window (the `desktop_multi_window` approach). | [06](06-multi-display.md#64-implementation) |

## Glossary

| Term | Meaning |
|---|---|
| **Game** | A RomM ROM record (`rom_id`). The unit the UI shows. |
| **ROM file** | One file of a game on the server (`rom_file_id`), with CRC/MD5/SHA-1 hashes. A game may have several (discs, DLC, updates, manuals). |
| **Install** | A verified local copy of some or all of a game's files on one device |
| **Player** | One way to run a platform's games: an emulator plus its launch spec, on one OS |
| **Save unit** | Whatever represents one game's save for one emulator: one file, several files, or a folder. It travels as a single file or a zip. |
| **Slot** | A named save line for a game. `autosave` is the default. Hardcore RetroAchievements saves use their own slot key. |
| **Channel / snapshot** | RomM 5.5's sync model. A channel is one playthrough of one ROM file. A snapshot is an immutable checkpoint of a save plus its states. |
| **Vault** | RommDeck's local version history of save units |
| **Ledger** | What RommDeck last agreed with the server, per game and slot |
| **Display** | A physical or OS-level screen |
| **Surface** | A RommDeck window on one display |
| **Role** | What a surface is for: Control, Companion, GameTarget or Off |
| **Display profile** | The role assignment remembered for one set of connected displays |
