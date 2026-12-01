# 4. Emulators and launching

RommDeck launches **external emulators** in v1: RetroArch and standalone emulators, through Android intents or desktop processes. Embedded libretro cores come later. Everything about emulators is **data** in a catalog, so supporting a new emulator or fixing a launch recipe does not need a code change.

## 4.1 The launch pipeline

There is exactly one launch function. Every way of starting a game goes through it: the Play button, "Download and play", a home tile, a companion screen's dashboard, a deep link or session recovery. Argosy had launch paths that skipped save sync; RommDeck cannot.

```mermaid
flowchart TD
  A["Play pressed"] --> B["Resolve player<br/>(§4.3)"]
  B --> C["Resolve display target<br/>(06 §6.2)"]
  C --> D{"Installed?"}
  D -- no --> E["Download and play<br/>(02 §2.6)"] --> F
  D -- yes --> F["Check BIOS<br/>(§4.8)"]
  F --> G["Materialise files:<br/>m3u, extraction, content URI"]
  G --> H["Pre-launch save sync<br/>(03 §3.9)"]
  H --> I["Write per-session overrides<br/>(e.g. RetroArch monitor index)"]
  I --> J["Start emulator on the target display"]
  J --> K["Record session (persisted)"]
  K --> L["Other screens switch to<br/>during-play content (06)"]
  L --> M["Detect session end (§4.7)"]
  M --> N["Post-session: cache and push save,<br/>record play time, restore screens"]
```

## 4.2 The emulator catalog

The catalog lives in the repository as YAML under `data/catalog/`. It is compiled to JSON at build time and bundled. Later, an updated catalog can be fetched from the repository, verified against a SHA-256 manifest. Users can add their own players, stored under ids prefixed `custom.`.

Two kinds of file:

**Platforms**, keyed by the **RomM platform slug** with aliases (ES-DE short names and RomM `fs_slug` variants). The `players` list is ordered by preference.

```yaml
# data/catalog/platforms/snes.yaml
id: snes
aliases: [sfc, superfamicom, super-nintendo]
name: Super Nintendo Entertainment System
players:
  - player: retroarch
    core: snes9x
  - player: retroarch
    core: bsnes
  - player: snes9x-standalone        # illustrative
bios: []                             # see §4.8
```

**Emulators**, with one launch spec per OS, capabilities and a save profile:

```yaml
# data/catalog/emulators/retroarch.yaml
id: retroarch
name: RetroArch
save_label: core                     # sync label = libretro core id (03 §3.4)
android:
  packages: [com.retroarch.aarch64, com.retroarch, com.retroarch.ra32]
  activity: com.retroarch.browser.retroactivity.RetroActivityFuture
  extras:
    ROM: "{rom.path}"
    LIBRETRO: "/data/data/{package}/cores/{core}_libretro_android.so"
    CONFIGFILE: "{retroarch.config}"
  flags: [new-task]
windows:
  executables: ["{steam}/steamapps/common/RetroArch/retroarch.exe", "C:/RetroArch-Win64/retroarch.exe"]
  args: ["-L", "{retroarch.cores}/{core}_libretro.dll", "{rom.path}", "--appendconfig", "{session.overrides}"]
macos:
  executables: ["/Applications/RetroArch.app/Contents/MacOS/RetroArch"]
  args: ["-L", "{retroarch.cores}/{core}_libretro.dylib", "{rom.path}", "--appendconfig", "{session.overrides}"]
capabilities:
  accepts_archives: per-core          # resolved from the core table
  wants_m3u: true
  display_selection: { windows: config-option, macos: config-option, linux: config-option, android: launch-display }
  draws_both_screens: false
  movable_while_running: false
  resumes: true
save_profile: retroarch               # resolved from retroarch.cfg (03 §3.5)
```

**Placeholders:**
- Game files: `{rom.path}`, `{rom.uri}` (a content URI from RommDeck's FileProvider), `{rom.dir}`, `{rom.stem}`, `{rom.m3u}`.
- Player: `{package}`, `{core}`.
- Locations: `{retroarch.config}`, `{retroarch.cores}`, `{bios.dir}`, `{steam}`.
- Session: `{session.overrides}`, `{display.index}`, `{display.x}`, `{display.y}`.

The YAML above is abridged. The authoritative schema, with every field and placeholder, is `data/catalog/README.md`. It adds conditional extras and arguments (`if:` groups), per-OS install-location placeholders (`{home}`, `{install.dir}`, `{xdg.*}`, `{storage.primary}`, `{env.*}`), `session_overrides`, and per-core capability flags. `{display.index}` is 1-based.

Android intents use explicit components and typed extras, the same model Cocoon's and iiSU's data use, expressed in RommDeck's own schema. Desktop launches use an executable plus an argument template, like ES-DE or Playnite.

## 4.3 Detecting emulators and choosing a player

**Detection:**

| OS | How |
|---|---|
| Android | Query the catalog's package names. The manifest lists them under `<queries>`, and the sideload build also declares `QUERY_ALL_PACKAGES` so user-added players work. RetroArch's installed cores cannot be listed (they live in its private folder), so a missing core surfaces as a launch error with a "how to install the core" hint. |
| Windows | In order: catalog paths, `PATH`, the installed-programs registry (Uninstall keys, matched by name), then a bounded search two folder levels below each fixed drive and the user's home for a folder named after the emulator (portable installs such as `C:\Apps\RetroArch`). Steam libraries and Scoop are among the catalog paths. Settings → Emulators → **Locate…** picks the executable by hand. RetroArch cores are listed from its cores folder. |
| macOS | `/Applications` and `~/Applications` app bundles, and "Browse…" |
| Linux | `PATH`, Flatpak (`flatpak run <id>`), AppImages in a user folder, and "Browse…" |

**Choosing the player for a launch.** The first match wins:
1. The per-game choice.
2. The per-platform default.
3. The first installed player in the catalog's order for that platform and OS.

If none is installed, the game page shows "No emulator installed for <platform>" with links to the emulators' official pages. Until managed setup arrives ([§4.9](#49-managed-emulator-setup-planned-m7), milestone M7), RommDeck does not download emulators itself.

## 4.4 Android launching

- **RetroArch:**
  - An explicit component (the installed package's `RetroActivityFuture`).
  - Extras: `ROM` (an absolute path), `LIBRETRO` (the core inside RetroArch's private folder) and `CONFIGFILE` (RetroArch's own config path).
  - RetroArch has its own all-files access, so it can read games in RommDeck's library folder.
- **Standalone emulators:** usually `ACTION_VIEW` with a `content://` URI from RommDeck's FileProvider, plus `FLAG_GRANT_READ_URI_PERMISSION` and ClipData. Some take a path extra instead. Each emulator's spec says which, and the launcher falls back to a plain path if the content-URI launch fails (Argosy does this).
- **The target display:** `ActivityOptions.setLaunchDisplayId()`, after checking `isActivityStartAllowedOnDisplay`; otherwise a normal launch.
- **Where RetroArch keeps saves (proposal P11).** Android stops other apps reading `Android/data/<package>/`, and newer RetroArch builds keep their config and saves there by default. The setup wizard:
  1. Tries to read RetroArch's config at its known shared-storage locations.
  2. If RetroArch's save or state folders are inside `Android/data` or unknown, explains how to set *Settings → Directory → Save Files / Save States* to a shared folder, suggesting `/storage/emulated/0/RetroArch/saves` and `…/states`.
  3. Asks the user to confirm that folder, and verifies it can read it.

  The check is `rd_core::onboarding::retroarch_verdict` (Android only; elsewhere there is nothing to check): *not installed*; *private* when RetroArch's settings put saves or states in `Android/data` or app-private storage; *unknown* when RommDeck cannot read RetroArch's settings (newer builds keep them in `Android/data`), unless the user confirmed the suggested folder and it can still be read (*confirmed*); *unreadable* when the folder exists but cannot be read; otherwise *shared*. Confirming creates `/storage/emulated/0/RetroArch/saves` and `…/states` when missing (RetroArch writes into them), checks RommDeck can read the saves folder, and keeps the confirmation (setting `retroarch_saves_confirmed`). That folder is also where the save locator looks when RetroArch's settings cannot be read (the catalog's `default_dirs`), so the two agree. The Emulators step and Settings → Emulators show the verdict with the steps to fix it.

  Shizuku and root access are out of scope for v1.
- **Package visibility, FileProvider authority, and the HOME role:** see [08](08-platforms.md#android).

## 4.5 Desktop launching

- **Start:** spawn the process with the argument template, working directory and environment. Flatpak players go through `flatpak run`.
- **Track it:** on Windows the emulator runs inside a **Job Object**, so the whole process tree is tracked (some emulators start a child process and exit), and "Quit game" can end it. On macOS and Linux RommDeck tracks the PID, or the Flatpak wrapper.
- **Put it on the chosen monitor**, preferring the emulator's own settings:

| Emulator | Method |
|---|---|
| RetroArch | `video_monitor_index` and `video_fullscreen` in a per-session file passed with `--appendconfig` |
| Dolphin | `-C Dolphin.Display.RenderWindowXPos=<x> -C Dolphin.Display.RenderWindowYPos=<y> -C Dolphin.Display.Fullscreen=True` |
| PPSSPP | `WindowX`, `WindowY` and `FullScreen` in its ini file |
| PCSX2, DuckStation | No monitor option. RommDeck finds the render window (Windows: `EnumWindows` by PID) and moves it onto the target monitor with `SetWindowPos` before it goes fullscreen. |
| melonDS, Azahar, Cemu | Their multi-window layouts can put the two screens on two monitors (see [06](06-multi-display.md#66-games-that-use-two-screens)) |

  - macOS: moving another app's window needs the Accessibility permission. That is an opt-in setting; without it RommDeck relies on the emulator remembering its screen.
  - Wayland: no app can move another app's window, so only emulator options or compositor rules help.
- **Focus.** On Windows RommDeck calls `AllowSetForegroundWindow` for the emulator so it can take focus, and its own companion windows are non-activating so they never steal the controller.
- **Quitting** from the companion dashboard closes the emulator gracefully first (a close request), and forces it only after a timeout and a confirmation. Forcing can lose unsaved in-game progress.

## 4.6 Where the catalog data comes from

Proposal P8:
- **Seed from GPL-3.0 sources**, with attribution in `data/catalog/SOURCES.md`:
  - NeoStation's system definitions (about 1,600 emulator entries, with desktop and Android launch data).
  - Argosy's emulator, save-path and BIOS registries.
- Add to them from the emulators' own documentation and from testing on devices.
- **Do not copy** the Cocoon or iiSU data sets (closed-source apps) or Daijisho's database (licence unclear). Cocoon's data is derived from Daijisho's.
- **Platform ids are RomM slugs**, so the catalog lines up with the library without guesswork.

## 4.7 Sessions and knowing when a game ends

A session row is written to SQLite *before* the emulator starts. It holds the game, player, display, start time, and the process or package. It is closed when the end is detected.

| OS | End detection |
|---|---|
| Windows | The Job Object reports that every process in the tree has exited |
| macOS, Linux | The tracked process exits |
| Android | No process information is available, so RommDeck combines signals: (1) its own activity on the Control display resumes or regains focus; (2) on multi-display setups, its activity on the game's display regains focus; (3) optionally, with the user-granted Usage Access permission, `UsageStatsManager` shows the emulator has left the foreground (end after several misses, as Argosy does). |

- **Settling on Android.** A resume in a launch's first 2 seconds does not end the session, because some devices bring RommDeck back briefly while switching to the emulator. If RommDeck is still in front 2.5 seconds after resuming, it reports the resume again: the emulator closed at once or never started, so the session ends (and the controller, suspended during play, works again).
- **"Maybe open" on Android.** After an Android session ends, the emulator may only be paused in the background. RommDeck marks each emulator package "maybe open" with its last game, until another game launches with that emulator or the device reboots (NeoStation's approach). While a game is "maybe open", background sync never writes its saves (see [03](03-save-sync.md#39-when-sync-runs)).
- **Short sessions** (under 30 seconds with no save write) are discarded. Their play time is held back until the session's save work has finished, so a discarded session never reaches RomM.
- **Recovery.** If RommDeck was killed during a session, the next start finds the open session row, runs the post-session save work, and estimates play time from the last heartbeat.

## 4.8 BIOS and firmware

- **The catalog lists BIOS files per platform:** file name, MD5, whether it is required, and where each player wants it (for example RetroArch's `system_directory`, or an emulator-specific folder).
- **RomM stores firmware per platform** (`GET /api/firmware?platform_id=…`). RommDeck downloads it on first need into `<app data>/firmware/<platform>/`, checks the MD5, and copies it into the player's BIOS folder.
- **Where RommDeck cannot write** (for example an emulator folder inside `Android/data`), the game page explains where the file must go.
- **The game page warns** before launch when a required BIOS file is missing and RomM does not have it.

## 4.9 Managed emulator setup (planned: M7)

The owner's goal: someone who has never installed an emulator launches RommDeck, signs in, and is ready to play. Installs RommDeck detects (§4.3) keep working. Managed setup is offered when nothing suitable is installed, and is never forced.

- **When.** A step of the onboarding wizard, right after pairing: "Set up emulators for your library". It is also in Settings → Emulators at any time. RommDeck looks at the platforms in the user's RomM library and proposes the catalog's recommended player for each. It shows what it will download, from where, and the total size, and installs everything after one confirmation. A game page with no player offers "Set up <emulator>" next to the official links.
- **Sources.** Only each emulator's official distribution: libretro's buildbot for RetroArch and its cores, and each project's own release page for standalone emulators. For each player and OS, the catalog holds the download source, the archive format, a hash where the project publishes one, and whether the project's licence and terms allow automated installs. RommDeck never re-hosts emulators, cores or BIOS files.
- **Desktop (Windows, macOS, Linux).** A RommDeck-managed install under `<app data>/players/<id>/`: RetroArch's portable layout on Windows, the app bundle on macOS, an AppImage on Linux. RommDeck writes the player's config:
  - save and state folders inside RommDeck's managed folder, so the save lookup (03 §3.5) is exact;
  - the BIOS folder pointed at RommDeck's firmware (§4.8);
  - controller autoconfig on, and a quit hotkey, so a player can leave a game with the controller alone.
  
  RetroArch cores come from the buildbot, only for the platforms in the library.
- **Android.** Apps cannot install other apps silently. RommDeck either downloads the official APK and hands it to the system installer (`PackageInstaller`: the user grants "install unknown apps" once and confirms each app), or opens the emulator's store, F-Droid or Obtainium page where that is the official channel. RommDeck then starts RetroArch once with a config it wrote (`CONFIGFILE`) that keeps saves in shared storage. That settles P11 without the manual steps.
- **Updates.** Managed players are compared with the catalog's latest known version. An update is offered, never applied during play, and keeps configs and saves.
- **Safety.** HTTPS only; size and hash checks where the project publishes them; extraction confined to the player's folder (no paths outside it); each emulator's name, source and licence shown before installing.
- **Open questions (decide before M7):**
  1. The default player per platform (a `recommended` flag in the catalog).
  2. RetroArch cores on Android: RetroArch keeps cores in its private folder, so RommDeck cannot install them. Rely on RetroArch's own core downloader with a guided step, or something better?
  3. Store builds: Google Play restricts `REQUEST_INSTALL_PACKAGES`, so a Play build (Later) would only link to store pages.
  4. Whether setup also fetches BIOS files from RomM straight away (BIOS from RomM is planned for M4).
