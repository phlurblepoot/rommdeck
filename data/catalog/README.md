# Emulator catalog

Everything RommDeck knows about emulators is data in this folder (design 04 §4.2): which players run each platform, how each emulator is found and launched on every OS, and where it keeps saves. Fixing a launch recipe or adding a player is a change here, not in code.

```
data/catalog/
  platforms/<platform id>.yaml   one file per platform
  emulators/<emulator id>.yaml   one file per emulator
```

- At build time, `core/crates/rd-emu/build.rs` compiles every `*.yaml` here into one JSON bundle that is embedded in the binary.
- At run time, `rd_emu::Catalog` validates it. The tests fail if the bundled catalog has any problem, so `cargo test -p rd-emu` checks a change.
- **Override directory.** `Catalog::load(Some(dir))` reads `dir/platforms/*.yaml` and `dir/emulators/*.yaml` on top of the bundled files. An entry with the same id replaces the bundled one; new ids are added. User players use ids starting with `custom.` (reserved: the bundled catalog cannot use it).

## Validation

Loading is strict, and every problem is reported at once, as `<file>: <message>`:

- Unknown keys are errors, at every level.
- The `id` must equal the file name without `.yaml`. Ids are lower-case letters, digits, `-` and `_`.
- Templates may only use known placeholders, and only those allowed in that field (see [Placeholders](#placeholders)). A placeholder that some launches do not have (a display position, the `.m3u`) must sit in an `if` group.
- A platform's players must name known emulators. A multi-core emulator needs a `core` that its `cores` table has; a single-core emulator takes none. A player cannot be listed twice.
- Aliases must be unique across all platforms, and cannot equal a platform id.
- Capabilities must agree with the rest: `per-core` needs a `cores` table, and then every core must say `accepts_archives` and `wants_m3u`; `display_selection` must cover exactly the OS blocks present; `config-option` needs an argument or session override that uses `{display.*}`.
- Android package names, intent flags and MIME types are checked; BIOS hashes must be 32 lower-case hex digits.

## Platform files

A platform is keyed by its **RomM platform slug** (`UniversalPlatformSlug` in RomM's `backend/utils/platform_slugs.py`), so the catalog lines up with the library without guesswork.

```yaml
# platforms/psx.yaml
id: psx
name: Sony PlayStation
aliases: [ps, ps1]
multi_disc: true
players:
  - { player: retroarch, core: swanstation }
  - { player: retroarch, core: pcsx_rearmed }
bios:
  - file: scph5501.bin
    md5: 490f666e1afb15b7362b406ed1cea246
    required: false
    description: PlayStation BIOS, NTSC-U
```

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | The RomM platform slug. Equals the file name. |
| `name` | yes | Display name. |
| `aliases` | no | Other names that resolve to this platform, case-insensitively: RomM's folder aliases (`PLATFORM_FS_ALIASES` in `platform_aliases.py`, such as `megadrive` → `genesis`) and ES-DE short names. Letters, digits, `-`, `_`, `+` and `.`. A name RomM maps to a *different* slug belongs to that platform (RomM maps `sfc` to `sfam`, so `sfc` is an alias of `sfam`, not of `snes`). |
| `multi_disc` | no | Games may come as several discs (default `false`). |
| `players` | yes | Players in order of preference. The first one installed wins unless the user chose another (design 04 §4.3). A player whose emulator has no block for the current OS is skipped there, so an Android-only player can come first. |
| `players[].player` | yes | An emulator id. |
| `players[].core` | for multi-core emulators | A core id from that emulator's `cores`. |
| `bios` | no | BIOS and firmware files the platform's players may need (design 04 §4.8). |
| `bios[].file` | yes | File name, as the player expects it in its BIOS folder. |
| `bios[].md5` | yes | Lower-case hex MD5 of the good dump. |
| `bios[].required` | no | `true` when the platform's players cannot run without it (default `false`). |
| `bios[].description` | no | Shown to the user. |

## Emulator files

```yaml
# emulators/retroarch.yaml (shortened)
id: retroarch
name: RetroArch
homepage: https://www.retroarch.com/?page=platforms
save_label: core
save_profile: retroarch
cores:
  snes9x: { name: Snes9x, accepts_archives: true, wants_m3u: false }
android:
  packages: [com.retroarch.aarch64, com.retroarch, com.retroarch.ra32]
  activity: com.retroarch.browser.retroactivity.RetroActivityFuture
  extras:
    ROM: "{rom.path}"
    LIBRETRO: "/data/data/{package}/cores/{core}_libretro_android.so"
    CONFIGFILE: { string: "{retroarch.config}", if: retroarch.config }
  flags: [new-task, clear-task]
windows:
  executables: ["C:/RetroArch-Win64/retroarch.exe", "{steam}/steamapps/common/RetroArch/retroarch.exe"]
  path_names: [retroarch.exe]
  args:
    - "-L"
    - "{retroarch.cores}/{core}_libretro.dll"
    - "{rom.path}"
    - if: session.overrides
      then: ["--appendconfig", "{session.overrides}"]
session_overrides:
  format: retroarch-cfg
  when: display
  values: { video_monitor_index: "{display.index}", video_fullscreen: "true" }
capabilities:
  accepts_archives: per-core
  wants_m3u: per-core
  display_selection: { android: launch-display, windows: config-option }
```

### Top level

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Emulator id. Equals the file name. Cannot contain `:` (player ids are `<emulator>:<core>`). For a standalone emulator it is also its **save label** (design 03 §3.4), so keep it stable and aligned with sigil's ids where they exist. |
| `name` | yes | Display name. |
| `homepage` | no | The official page, linked when no player is installed. RommDeck never downloads emulators. |
| `save_label` | yes | `core`: saves sync under the libretro core id (RetroArch). `emulator`: under the emulator id. |
| `save_profile` | yes | How a game's save files are found. `retroarch`: from `retroarch.cfg` (design 03 §3.5). `none`: not supported yet (standalone save profiles come in Milestone 4). |
| `save_extension` | when `save_profile` is `none` | The save file's extension without the dot, part of the save lineage. `zip` for multi-file units. Defaults to `srm` for `retroarch`. |
| `cores` | for multi-core players | Map of libretro core id → core (below). |
| `android`, `windows`, `macos`, `linux` | at least one | How to find and launch it on that OS (below). An emulator without a block for an OS is not offered there. |
| `session_overrides` | no | A per-session config file RommDeck writes before launch (below). |
| `capabilities` | yes | Below. |

### `cores.<id>`

The key is the libretro core id (`snes9x`, `mednafen_psx_hw`): the core's file name stem and, for RetroArch, the save label.

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | The libretro core name (`Snes9x`, `mGBA`, `Beetle PSX HW`). RetroArch names its per-core save and state folders after it. On desktop the core's `.info` file overrides it when RommDeck can read one. |
| `accepts_archives` | when the capability is `per-core` | RetroArch opens `.zip`/`.7z` content itself for this core. Otherwise RommDeck extracts the game first. |
| `wants_m3u` | when the capability is `per-core` | Multi-disc games launch through their `.m3u` playlist. |

### `android`

| Field | Required | Meaning |
|---|---|---|
| `packages` | yes | Package names, most preferred first. Detection picks the first one installed. They also go in the app manifest's `<queries>`. |
| `activity` | one of `activity`/`action` | Fully qualified activity class for an explicit component. May use `{package}`. |
| `action` | | Intent action (`android.intent.action.VIEW`). May use `{package}`. |
| `data` | no | The intent's data URI, usually `"{rom.uri}"`. |
| `mime_type` | no | The intent's MIME type. |
| `extras` | no | Map of extra name → value. A string is a string extra (a template). For other types use a one-key map: `{ bool: true }`, `{ int: 3 }`, `{ long: 3 }`, `{ string_array: ["{rom.path}"] }`, `{ string: "…" }`. Add `if: <placeholder>` to send the extra only when that placeholder has a value. |
| `flags` | no | Any of `new-task`, `clear-task`, `clear-top`, `no-history`, `grant-read-uri`. |
| `config_files` | no | Where the emulator keeps its config, most likely first. The first that exists is used; otherwise the first one is where the emulator will create it. |
| `default_dirs.saves`, `default_dirs.states` | no | Where saves and states go when the config does not set a folder. |

### `windows`, `macos`, `linux`

| Field | Required | Meaning |
|---|---|---|
| `executables` | one of these three | Candidate executable paths, most preferred first. A path with `{steam}` is tried in every Steam library. macOS app bundles are listed by their inner executable (`/Applications/RetroArch.app/Contents/MacOS/RetroArch`). |
| `path_names` | | Executable names looked up on `PATH` (`retroarch`, `retroarch.exe`). Tried after `executables`. |
| `flatpak` | | Linux only: the Flatpak application id, tried last. The emulator then runs as `flatpak run <id> <args>`. |
| `args` | yes | The argument list. Each item is a template, or a group `{ if: <placeholder>, then: [templates] }` passed only when that placeholder has a value. |
| `cwd` | no | Working folder. Left out when it cannot be resolved (a Flatpak has no install folder). |
| `env` | no | Map of extra environment variables (templates). |
| `config_files` | no | As on Android. |
| `cores_dirs` | no | Candidate cores folders. The config's own `libretro_directory` wins when it exists. |
| `default_dirs.saves`, `default_dirs.states` | no | As on Android. |

### `session_overrides`

A file RommDeck writes for each launch, whose path fills `{session.overrides}`.

| Field | Required | Meaning |
|---|---|---|
| `format` | yes | `retroarch-cfg`: `key = "value"` lines for RetroArch's `--appendconfig`. |
| `when` | yes | `display`: only when the game targets a specific desktop monitor. `always`: every desktop launch. |
| `values` | yes | Map of config key → value (templates). |

### `capabilities`

| Field | Required | Meaning |
|---|---|---|
| `accepts_archives` | yes | `true`, `false` or `per-core`. Whether the player opens `.zip`/`.7z` files itself. |
| `wants_m3u` | yes | `true`, `false` or `per-core`. Whether multi-disc games launch through their `.m3u`. |
| `display_selection` | yes | Map of OS → how the game is put on the chosen display (design 04 §4.5, 06 §6.2). `config-option`: the emulator's own option, through `args` or `session_overrides`. `window-move` (desktop): RommDeck moves the emulator's window onto the monitor after start (Windows). `launch-display` (Android): `ActivityOptions.setLaunchDisplayId`. `none`. One entry per OS block, no more. |
| `draws_both_screens` | no | Draws both screens of a dual-screen system itself, so it needs its own first display (06 §6.6). Default `false`. |
| `movable_while_running` | no | Its window can move to another display mid-game. Default `false`. |
| `resumes` | no | Can resume a game it holds in the background. Default `true`. |

## Placeholders

`{name}` in a template; `{{` and `}}` are literal braces.

| Placeholder | Value | Allowed in |
|---|---|---|
| `{rom.path}` | Absolute path of the file the emulator opens (the `.m3u` when the player wants one). | launch |
| `{rom.uri}` | The same file as `rommdeck-file://<absolute path>`. The Android launcher turns it into a FileProvider content URI with a read grant. | launch |
| `{rom.dir}`, `{rom.stem}` | That file's folder, and its name without the extension. | launch |
| `{rom.m3u}` | The game's `.m3u` (multi-disc games only: use it in an `if` group). | launch |
| `{package}` | The installed Android package. | Android launch, activity, action, locations |
| `{core}` | The libretro core id. | launch (multi-core emulators) |
| `{retroarch.config}` | The player's config file. | launch |
| `{retroarch.cores}` | Its cores folder. | launch |
| `{bios.dir}` | Its BIOS folder (RetroArch's `system_directory`). | launch |
| `{session.overrides}` | The per-session override file. | launch (needs `session_overrides`) |
| `{display.index}` | The target monitor's 1-based number in the OS's order (RetroArch's `video_monitor_index`). | desktop launch (in an `if` group), session values with `when: display` |
| `{display.x}`, `{display.y}` | The target monitor's top-left corner in virtual-screen coordinates. | as above |
| `{install.dir}` | The folder holding the detected executable. | launch, locations |
| `{home}` | The user's home folder. | executables, locations |
| `{steam}` | Each Steam library folder (from `libraryfolders.vdf`). | executables |
| `{xdg.config}`, `{xdg.data}` | `$XDG_CONFIG_HOME` (or `~/.config`) and `$XDG_DATA_HOME` (or `~/.local/share`). For a Flatpak install, the app's own `~/.var/app/<id>/config` and `…/data`. | executables, locations |
| `{storage.primary}` | Android's primary shared storage, `/storage/emulated/0`. | locations |
| `{env.NAME}` | An environment variable (case-insensitive on Windows), such as `{env.APPDATA}` or `{env.ProgramFiles(x86)}`. A candidate whose variable is unset is skipped. | executables, locations |

"Locations" are `config_files`, `cores_dirs` and `default_dirs`; "launch" is `args`, `cwd`, `env`, `data`, `extras` and session override values.

## Adding things

- **A platform:** add `platforms/<RomM slug>.yaml`. Check the slug in RomM's `platform_slugs.py`, and the folder aliases in `platform_aliases.py`.
- **A RetroArch core:** add it to `emulators/retroarch.yaml` under `cores` with its libretro core name (the `corename` in the core's `.info` file), then list it in the platforms that use it.
- **A standalone emulator:** add `emulators/<id>.yaml`. Choose the id carefully: it is the save label on every device.
- Record where each new fact comes from in [SOURCES.md](SOURCES.md). Do not copy Cocoon, iiSU or Daijisho data.
