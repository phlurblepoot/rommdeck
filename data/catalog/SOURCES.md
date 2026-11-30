# Catalog sources and attribution

The catalog holds facts about other software: package names, activity names, install paths, core names and file hashes. This file records where each fact came from (design 04 §4.6, proposal P8).

Rules:
- GPL-3.0 sources (NeoStation, Argosy) may be used, with attribution here.
- **Never** copy the Cocoon or iiSU data sets (closed-source apps) or Daijisho's database (licence unclear). Cocoon's data derives from Daijisho's. None of their data is used here.
- No BIOS files or games are in the repository. Only the hashes that identify good BIOS dumps are.

## Sources

| Source | Licence | Used for |
|---|---|---|
| **NeoStation** (`misobadev/neostation-frontend`), `assets/systems/*.json`, `lib/services/linux_emulator_discovery.dart`, `lib/services/game/game_launch_service.dart` | GPL-3.0 | RetroArch's Android packages and `RetroActivityFuture` component; desktop executable names (`retroarch`, `retroarch.exe`) and `-L <core> <rom>` arguments; the Flatpak id `org.libretro.RetroArch`; Linux cores folder candidates (`~/.var/app/org.libretro.RetroArch/config/retroarch/cores`, `~/.config/retroarch/cores`, `/usr/lib/libretro`, `/usr/lib64/libretro`, `/usr/local/lib/libretro`); the macOS cores folder; melonDS Android's per-build `<package>.LAUNCH_ROM` action and data-URI launch, and its nightly package; Mupen64Plus FZ's packages, `SplashActivity` and `ACTION_VIEW` launch. |
| **Argosy** (`rommapp/argosy-launcher`), `data/emulator/EmulatorRegistry.kt`, `RetroArchConfigParser.kt`, `BiosPathRegistry.kt` | GPL-3.0 | The six Android `retroarch.cfg` locations and their order (traced there to RetroArch's `UserPreferences.getDefaultConfigPath` and `platform_unix.c`); RetroArch's save-folder rules (`savefile_directory`, `savefiles_in_content_dir`, the sort-by-core and sort-by-content flags and their state equivalents, the libretro core *name* as the folder); RetroArch's intent flags (new task, clear task); melonDS Android's `EmulatorActivity`; core names (`Mupen64Plus-Next`, `Genesis Plus GX`, `PCSX-ReARMed`, `Beetle PSX HW`); BIOS MD5s for `scph5500.bin`, `scph5501.bin`, `scph5502.bin`, `gba_bios.bin`, `bios7.bin`, `bios9.bin`. |
| **RomM** (`rommapp/romm`), `backend/utils/platform_slugs.py`, `backend/utils/platform_aliases.py`, `backend/handler/sync/retroarch/emulator_names.py`, `backend/models/fixtures/known_bios_files.json` | AGPL-3.0 | Platform ids (`UniversalPlatformSlug`) and folder aliases (`PLATFORM_FS_ALIASES`: `megadrive`, `megadrivejp`, `megadrive-msu`, `msu-md` → `genesis`; `ps` → `psx`; `sfc` → `sfam`; `snes-msu1` → `snes`; `gb2players`, `gbc2players`, `gba2players`); the libretro core ids used as save labels and the RetroArch folder name of each core (`Snes9x`, `bsnes`, `FCEUmm`, `Nestopia`, `Mesen`, `Gambatte`, `SameBoy`, `mGBA`, `PicoDrive`, `SwanStation`, `melonDS`, `DeSmuME`); a cross-check of every BIOS MD5, and the `disksys.rom` MD5. Only these facts are used, no code. |
| **RetroArch** (libretro), its documentation and source (`runloop.c`, `config.def.h`, `frontend_driver` defaults) | GPL-3.0 | `--appendconfig`, `video_monitor_index` (0 = automatic, 1…n = monitor) and `video_fullscreen`; `retroarch.cfg` syntax (`key = "value"`, `#` comments, `:` for the application folder, `~` for home, `default` for unset); the save and state naming (`<stem>.srm`, `.rtc`, `.state`, `.state<N>`, `.state.auto`, `.png` thumbnails); the default folders (`:\saves` on Windows, `~/.config/retroarch/saves` on Linux, `~/Library/Application Support/RetroArch` on macOS, `/storage/emulated/0/RetroArch/saves` on Android); the Windows installer's `C:\RetroArch-Win64`; cores' `need_fullpath`/archive handling behind `accepts_archives`, and `.m3u` support behind `wants_m3u`. |
| **ES-DE** system short names | MIT | Aliases `snesna`, `megadrivejp`, `sfc`. |
| **NeoStation** folder names | GPL-3.0 | Aliases `fc` (famicom), `md` (genesis), `ps1` (psx), `ds` (nds). |
| **Scoop** `extras/retroarch` manifest, **Steam** app layout | | `{home}/scoop/apps/retroarch/current/retroarch.exe`; `{steam}/steamapps/common/RetroArch/…`. |

## Not yet verified on a device

These entries are reasonable guesses and should be confirmed during the device round (roadmap, Milestone 1 step 11). Fix them here if they are wrong; no code change is needed.

- Linux Steam RetroArch: `{steam}/steamapps/common/RetroArch/retroarch` (the Steam build's file layout on Linux).
- macOS Steam RetroArch: `{steam}/steamapps/common/RetroArch/RetroArch.app/Contents/MacOS/RetroArch`.
- macOS default save and state folders when `retroarch.cfg` leaves them unset.
- Windows `{env.ProgramFiles}/RetroArch/retroarch.exe` and `C:/RetroArch/retroarch.exe` (non-default installer folders).
- Linux AppImage location `{home}/Applications/RetroArch-Linux-x86_64.AppImage`.
- `accepts_archives` for `bsnes`, `melonds` and `desmume`, which ask RetroArch for a full path; RetroArch still extracts archives for them to a temporary folder.
- melonDS Android and Mupen64Plus FZ with RommDeck's FileProvider URIs; `accepts_archives` is `false` for both until tested.
