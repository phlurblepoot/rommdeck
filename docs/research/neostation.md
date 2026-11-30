# NeoStation frontend: research notes

Source: `misobadev/neostation-frontend`, shallow clone at `/home/user/misobadev/neostation-frontend`, HEAD `c5e84a0` ("feat(neosync): save revisions (#897)"), version `1.0.0-rc.2+3002`.
License: **GPL-3.0**. These notes describe mechanisms in my own words. No code was copied. All paths are relative to the repo root unless noted.

Scale: about 1,141 Dart files, 455 test files (67 of them RomM-specific), SQLite schema at version 199 (`lib/data/datasources/sqlite_service.dart:474`).

---

## 0. TL;DR

- NeoStation is a **Flutter** launcher for **Windows, Linux, macOS and Android** (no iOS, no web). It is controller-first and landscape-only. It **does not run emulators itself**: it launches RetroArch or standalone emulators through Android intents or desktop processes, using per-system JSON definitions.
- The **local library is filesystem-scan based** (`user_roms`, keyed by `rom_path`). **RomM is a separate tab** (live browse plus download), not the library itself. A RomM game only joins the real library after it is downloaded into a ROM folder and the normal scanner indexes it. Library search does merge remote RomM hits into its results.
- RomM integration is deep and battle-hardened. It covers OAuth2 password grant with tiered scopes or a Client API Token, browse and search, single and bulk download with zip/7z extraction and `.m3u` creation, metadata and art import, **save and state sync** (per game, keyed by RomM `rom_id`), and **playtime sync** through `/api/play-sessions`.
- Save sync is built on **mtime plus MD5 plus RomM's `content_hash`**, with a per-file local ledger. "Prefer local after a session ends" applies, but the remote copy is **backed up first** when both sides changed. RomM has no revision/ETag concurrency, so the code compensates with many local guards. The guards cover: open emulator on Android, launch deadline, core-mismatch on states, shared memory cards, datetime-tagged slot names, and failed-write rollback.
- Sync runs **before launch** (download-only, 8 s budget), **after exit** (upload-capable), on **app return** (Android), and as a **pending-upload sweep** 30 s after connecting. There is no global background pull.
- Not synced to RomM: favorites, collections (read-only), ratings, notes, settings, screenshots, firmware. The `firmware.read` scope is requested but never used. RetroAchievements progress is read from `/api/users/me` only.

---

## 1. Overall architecture

### 1.1 Layering and state management

The architecture is documented in `ARCHITECTURE.md` and `AGENTS.md`. Dependencies are strictly one-directional:

```
screens/ widgets/  →  providers/ (ChangeNotifier)  →  services/  →  repositories/  →  data/datasources/ (SQLite)
```

- **State**: the `provider` package with `ChangeNotifier` classes, plus a lot of static singletons. Examples: `GameSessionManager` (all static), `SyncManager.instance`, `OpenGameGuard.instance`, and the static shared HTTP client in `RommService`. Navigation uses plain `Navigator.push`, with no router. Top-level tabs are indices in `AppScreen` (`lib/screens/app_screen.dart:54-67`).
- **Services** must not touch SQLite directly. **Repositories** are the only callers of `SqliteService`. This rule is enforced by convention and doc only.
- The files are very large. Examples: `lib/sync/providers/romm_provider.dart` is 3,631 lines, `lib/providers/romm_provider.dart` is 3,106, `lib/services/romm_service.dart` is 2,287, and `lib/providers/neosync/neosync_core.dart` is 88 KB. The code is heavily commented, and many comments are bug post-mortems. Older NeoSync code has Spanish comments.
- **Localization**: a custom map-based scheme with 12 languages (`lib/l10n/app_locale*.dart`). A missing key is an analyzer error.
- **Sizing**: `flutter_screenutil` for every dimension.

### 1.2 Platforms and platform-specific pieces

| Platform | Specifics |
|---|---|
| Android | Kotlin `MainActivity.kt` (2,800 lines) and `EmulatorLauncher.kt` (intent building, SAF URI to FileProvider rewrap). Requires `MANAGE_EXTERNAL_STORAGE`, and ROM folders are SAF `content://` tree URIs mapped to real paths (`UserDataLocationService.safUriToRealPath`). Immersive mode and landscape lock. **Dual-screen handhelds** (AYN Thor and similar) get a second Flutter engine with entrypoint `subDisplay()` in `lib/main.dart`, driven by the vendored `packages/sub_screen`. That engine shares state only via SQLite (`android/CLAUDE.md`, `plans/dual-screen-plan.md`). |
| Windows/Linux/macOS | `window_manager` and `fullscreen_window`. Emulator processes are spawned with `Process.start`. Linux has a Flatpak host-spawn helper (`lib/services/linux_host_process.dart`), and the emulator JSON carries `flatpak` and `emudeck_launcher` fields. Install-location discovery lives in `lib/services/windows_emulator_discovery.dart` and `linux_emulator_discovery.dart`. |
| All | Credential storage chain in `lib/services/credential_store.dart`: OS keychain via `flutter_secure_storage`, then an encrypted file in the user-data dir, then memory only. On SteamOS/Bazzite the encrypted file is preferred because no Secret Service exists. |

### 1.3 Native code in `packages/`

| Package | What it is | Purpose |
|---|---|---|
| `flutter_7zip` | FFI bindings plus a vendored 7-Zip C source tree (`src/7zip/C/*.c`) | Extracting 7z archives, including RomM downloads (`lib/services/romm_archive_service.dart`). ZIP goes through the Dart `archive` package. RAR is only recognized, never extracted. |
| `flutter_chd` | Thin C layer over vendored **libchdr** (`src/flutter_chd.c`, `src/libchdr/…`) | **RetroAchievements disc hashing** of `.chd` images. It exposes "read the 2048-byte user-data of sector N of track T", and the ISO9660 parsing and MD5 happen in Dart (`lib/utils/disc/chd_disc_image.dart`). |
| `fvp` | Vendored fvp 0.40.0 (MDK video player), C++/ObjC | Game preview videos. It was vendored to move native player deletion off the UI isolate, which fixed an Android ANR (`packages/fvp/NEOSTATION.md`). |
| `gamepads*` | Fork of Flame's `gamepads`: Kotlin (Android), Swift (macOS), C++ (Linux evdev, Windows) | Raw controller events. |
| `sub_screen` | Vendored, because the upstream repository is gone. Kotlin. | Second display and second engine on Android. |

**There is no libretro runner and no embedded emulation core.** Everything is an external process or intent.

### 1.4 Storage

- **SQLite** via the `sqlite3` FFI package, wrapped in a small adapter that imitates the sqflite API (`lib/data/datasources/sqlite_service.dart`). The file is `data.sqlite`. It runs WAL with `busy_timeout`, and heavy queries go through `Isolate.run`.
- Migrations live in `lib/data/datasources/sqlite_migrations.dart` (8,000+ lines, about 199 versions). **A downgrade recreates the database** and wipes local data (`lib/data/datasources/CLAUDE.md`). Migration hygiene rules (renumbering, idempotent backfills) are spelled out there because they were burned more than once.
- Core tables: `app_systems`, `app_emulators`, `user_roms` (the scanned library, `UNIQUE(rom_path)`, with play_time, last_played, is_favorite, cloud_sync_enabled and scraped fields), `user_config`, `user_collections` and `user_collection_items` (local collections), and the scraper tables.
- RomM tables (all in `sqlite_migrations.dart:26-140`):
  - `user_romm_config`: a single row holding server_url, username, access/refresh token, expiry and last_verified. The password and API key moved to `CredentialStore`. The legacy base64 columns are migrated out (`lib/repositories/romm_repository.dart`).
  - `app_romm_rom_map`: (romname, system_folder) → romm_rom_id, romm_fs_name, and `link_source` ∈ {download, auto, manual}. **This row is the gate for save sync.**
  - `app_romm_play_sessions`: the playtime **outbox**, with `UNIQUE(romm_rom_id, start_time)` mirroring RomM's dedupe key.
  - `app_romm_playtime_state`: a per-ROM ledger with `pushed_ms`, `remote_applied_ms` and `last_pulled_at`.
  - `app_neo_sync_state`: provider-scoped sync ledger with columns (provider, file_path, local_modified_at, cloud_updated_at, file_size, file_hash, remote_revision), `UNIQUE(provider, file_path)`. RomM rows use `provider='romm'`.
- System and emulator definitions are **JSON assets** (`assets/systems/*.json`, 127 files). They are updated **over the air** from GitHub raw (`lib/services/systems_update_service.dart:15-20`, `assets/manifest.json` `latest_version`).

---

## 2. RomM integration (highest priority)

Main files:
- `lib/services/romm_service.dart`: HTTP client, auth, every endpoint.
- `lib/providers/romm_provider.dart`: connection state, browse, downloads, platform mapping, metadata import.
- `lib/providers/romm_bulk_sync.dart`: download a whole platform or collection.
- `lib/sync/providers/romm_provider.dart`: **save/state sync** (`RomMSyncProvider`).
- `lib/services/romm_playtime_service.dart`, `lib/repositories/romm_playtime_repository.dart`: playtime.
- `lib/services/romm/romm_library_linker.dart`, `lib/utils/romm_local_matcher.dart`, `lib/repositories/romm_save_map_repository.dart`: linking local files to RomM ROMs.
- `lib/services/romm_archive_service.dart`: installing downloads.
- UI: `lib/screens/romm_screen/*` (tab, connect form, browser), `lib/screens/saves_screen/*` (server save inventory and kept copies), `lib/screens/game_screen/game_settings_dialog/romm_match_picker_*` (manual link).

### 2.1 Authentication

Both modes are handled in `RommService` (`romm_service.dart:137-713`).

1. **OAuth2 password grant**: `POST /api/token`, form-encoded with `grant_type=password`, username, password and an explicit `scope` (`:523-608`).
   - RomM issues an **empty-scope token** if `scope` is not passed, so scopes are always explicit.
   - Base scopes: `me.read roms.read platforms.read assets.read assets.write collections.read firmware.read` (`:167-168`).
   - **Tiered fallback** (`:537-568`): RomM rejects the whole grant with 403 if any requested scope is outside the user's allowance. The code first asks for base + `roms.user.read roms.user.write` (playtime) + `devices.read` (needed to read play sessions on RomM 5.4+). On 403 it retries without `devices.read`, and on another 403 it retries with base only. That last case marks playtime sync unavailable rather than failing login.
   - The token response's `access_token`, `refresh_token` and `expires` (seconds) are stored. Expiry is converted to an absolute ms timestamp (`:638-668`).
   - **Refresh**: the token is treated as expired 30 s early (`:413-422`). A refresh posts `grant_type=refresh_token` (`:610-636`). If the refresh fails, it falls back to a full password re-auth, which is why **the password is persisted** in the credential store.
   - **Retry policy** (`_sendWithAuthRetry`, `:733-773`): every authed call gets one retry. A 401 triggers a refresh. A 403 triggers a full re-auth, because a cached token may predate newly added scopes.
2. **Client API Token** (`rmm_…`): sent as `Authorization: Bearer <key>`. It has no expiry and no refresh. It is validated by `GET /api/users/me`, which also supplies the username for display (`:459-520`). An API key never retries on 401/403.

Other connection details:
- **Session epoch** (`_session`, `:326-339`): each `configure()` bumps a counter, and any request started under an older connection is dropped. This prevents leaking credentials to a new server or storing a stale token.
- **Base URL normalization**: no scheme becomes `https://`. TLS failure is reported, never silently downgraded to http.
- **Self-signed certificates**: `badCertificateCallback` **always returns true** (`:202-205`). This means *any* certificate is accepted, so tokens and passwords are MITM-able. It is a weakness, not a model to copy. A better approach is opt-in trust-on-first-use or certificate pinning per server.
- **Bearer only to same origin**: covers from IGDB and other CDNs never get the token (`imageHeadersFor`, `:1343-1358`).
- **Restore at startup** (`RommProvider.initialize`, `lib/providers/romm_provider.dart:502-569`): saved config is restored, the provider is marked *connected immediately* (offline-friendly), and the connection is verified in the background. Only a definite 401/403 flips it to error. Unreachable or timeout is treated as normal offline. Refreshed tokens are re-persisted after each browse call (`_persistRefreshedTokens`, `:3027`).
- **Connect UI**: `lib/screens/romm_screen/romm_connect_content.dart` offers a server URL plus either username/password or an API key. There is no QR code or device-pairing flow.
- Failures map to a localized enum `RommFailure` (tls, unreachable, timeout, invalidCredentials, invalidApiKey, unexpectedStatus, notRomm, serverError) (`romm_service.dart:22-54`). "notRomm" detection works by checking that a 200 response is JSON of the right shape. Routers and SPAs answer 200 HTML.

### 2.2 Every RomM endpoint used

| Method | Path | Used for | Where |
|---|---|---|---|
| POST | `/api/token` | Password grant (scoped, tiered fallback) and refresh grant | `romm_service.dart:432-441, 523-636` |
| GET | `/api/users/me` | Verify connection and API key, resolve username, and **RA progression** (`ra_progression.results[].{rom_ra_id,num_awarded}`) | `:459-520, 694-713, 853-877` |
| GET | `/api/platforms` | Platform list. Platforms with `rom_count == 0` are hidden, and unsupported ones are sorted last. | `:833-845` |
| GET | `/api/collections` | User collections (browse only) | `:881-887` |
| GET | `/api/collections/virtual?type=collection` | RomM auto-generated "virtual" collections | `:892-902` |
| GET | `/api/roms?limit&offset&order_by=name[&platform_ids…][&collection_id][&virtual_collection_id][&search_term][&genres…][&companies…]` | Paged browse, library-wide search (merged into local search), bulk-sync enumeration, link pass, manual match picker. Returns `{items,total,filter_values}`. The parameter is **`platform_ids` (plural)**; a singular `platform_id` is ignored. | `:920-1041` |
| GET | `/api/roms?order_by=last_played&order_dir=desc&limit=25` | "Recently played" candidates for the playtime pull. This ordering **filters out never-played ROMs**, and `order_dir` defaults to ascending. | `:950-969` |
| GET | `/api/roms/{id}` | ROM detail (`files[]`, `ss_metadata`, `merged_screenshots`, `summary`, `metadatum`, provider ids) for metadata and art import and the Saves tab | `:1065-1081` |
| GET | `/api/roms/{id}/content/{fs_name}` | **ROM download**, streamed. Multi-file ROMs arrive as a zip. | `:1470-1611` |
| GET | `{url_cover}` / `{path_cover_small|large}` / `/assets/romm/resources/{ss_metadata.*_path}` | Covers, fanart, wheel/logo, screenshots, video. Image bytes are **sniffed**, because a missing resource returns 200 with the SPA HTML shell. | `:1094-1260, romm_provider.dart:2591-2719, 2800-2810` |
| GET | `/assets/platforms/{slug}.svg` | Platform icon. CSS classes are inlined so flutter_svg renders them. | `:1362-1430` |
| GET | `/api/saves?rom_id=` and `/api/states?rom_id=` | Per-game sync listing. One retry on 5xx with jitter. | `:1657-1726` |
| GET | `/api/saves` and `/api/states` (no filter) | Every save for shared memory cards (PS2/DC), and the Saves tab inventory | `:1669-1680` |
| GET | `/api/saves/{id}/content` | Save bytes (saves only; fallback) | `:1732-1735` |
| GET | `{download_path}` = `/api/raw/assets/{file_path}/{file_name}?timestamp=…` | Canonical byte download for **saves and states**. Path segments are re-encoded one by one, because RomM returns this path unencoded. | `:1746-1832` |
| POST | `/api/saves?rom_id&overwrite&emulator&slot[&device_id]` (multipart `saveFile`) | Create a save. Always sent with `emulator=neostation` and `slot=autosave`. | `:1839-1856, 1933-1962` |
| POST | `/api/states?rom_id&overwrite&emulator` (multipart `stateFile`) | Create a state (no slot support server-side) | `:1863-1880` |
| PUT | `/api/saves/{id}` (multipart `saveFile`) | **Update an existing save in place.** See the quirk below. | `:1884-1931` |
| PUT | `/api/states/{id}` (multipart `stateFile`) | Update an existing state in place | `:1894-1900` |
| POST | `/api/saves/delete` body `{"saves":[ids]}` | Delete server saves from the Saves tab | `:2130-2162` |
| POST | `/api/states/delete` body `{"states":[ids]}` | Delete server states | same |
| POST | `/api/play-sessions` body `{"sessions":[{rom_id,start_time,end_time,duration_ms}]}` | Push play sessions. Batches of at most 100. Per-entry results are created, duplicate or error. | `:2176-2221` |
| GET | `/api/play-sessions?rom_id=&start_after=1970-01-01T00:00:00Z` | Pull every session for a ROM. `start_after` is needed to bypass the default 50-row cap. | `:2229-2251` |

**Not used**: anything under `/api/devices` (no device registration, and `device_id` is never actually sent even though the method accepts one), firmware endpoints (despite requesting `firmware.read`), screenshot upload, collection writes, favourites, ratings/notes, heartbeat, websockets, RomM's in-browser player.

### 2.3 RomM API quirks the code learned the hard way (valuable for a new client)

Each of these is documented in comments at the cited lines.

1. **Naive UTC timestamps.** RomM serializes datetimes without a zone. Parsing them as local time skews newer/older comparisons by the UTC offset. The code reinterprets zone-less strings as UTC (`lib/models/romm_asset.dart:96-127`, `lib/models/romm_play_session.dart:46-66`).
2. **POST with `overwrite=true` from a different `emulator` label corrupts an asset.** RomM matches assets on `(rom_id, file_name)` but stores the file under a directory named after `emulator`. The row is updated while the bytes go to a different directory, so downloads keep serving the old file. The fix is to **always PUT `/api/{saves|states}/{id}` for an existing asset** and use a **constant** label (`neostation`) on create (`romm_service.dart:1902-1931`, `sync/providers/romm_provider.dart:208-220`).
3. **Slotted uploads get renamed** to `<name> [YYYY-MM-DD_HH-MM-SS].<ext>`. A slot is how RomM pairs "the same save" across clients (another client, `lodor`, uses `autosave`). NeoStation creates saves with `slot=autosave`, then strips the datetime tag when writing locally. It uses its own regex because `file_name_no_tags` also strips legitimate `[Hack]` tags (`sync/providers/romm_provider.dart:227-243, 1566-1596`). A slot accumulates one row per upload, so the listing is collapsed to the **newest asset per local name** (`latestPerLocalName`, `:1633-1667`).
4. **States**: no `slot` parameter, no `content_hash`, and no `/content` route. Use `download_path`.
5. **`content_hash`** is an MD5 of the bytes for normal files, but for zip files it is computed **entry-wise**. Never compare it to a byte MD5 for zipped saves (`:1922-1946`).
6. **`download_path` is unencoded.** A `#` in a save name breaks a naive URL parse (`romm_service.dart:1793-1832`).
7. **`/api/roms` list responses have empty `files[]`.** Use `has_multiple_files` to detect multi-file ROMs (`lib/models/romm_rom.dart:62-74`).
8. `ss_metadata.*_path` values are relative to `/assets/romm/resources/`. Requested bare, they return the SPA HTML with status 200 (`romm_provider.dart:2800-2810`).
9. **Play sessions**: dedupe on `(rom_id, start_time)` after the server truncates microseconds, so the client sends whole-second UTC. `device_id` is only kept for devices registered through RomM's device-auth flow, so sessions pushed with a user token come back with `device_id: null`. That makes attribution impossible and forced the ledger design in §2.7.
10. **Scope denial is all-or-nothing** at `/api/token`, which is the reason for the tiered request.
11. `/api/platforms` returns every platform RomM knows about. Filter on `rom_count > 0`.
12. **Unknown cover**: cover candidates are `url_cover` (provider original), then `path_cover_large`, then `path_cover_small`. Any of them may be missing. Grid tiles walk the list small-first (`romm_service.dart:1271-1315`).

### 2.4 How the RomM library is modeled locally

- **No local mirror of the RomM catalog.** Platforms, collections and ROM pages are fetched live and kept only in memory on `RommProvider`. Pages hold 50 ROMs, `order_by=name`, `limit`/`offset`, and "has more" means the page came back full. A generation counter drops stale pages when the user changes filter mid-flight (`romm_provider.dart:160-174, 902-973`). Covers are cached only in Flutter's in-memory `ImageCache`, fetched with a LIFO semaphore of 5 so on-screen tiles win (`lib/services/romm/romm_cover_image_provider.dart`). A "dead cover" set remembers definite 404s, but only definite ones; timeouts stay retryable (`romm_service.dart:99-135, 1185-1209`).
- There is no incremental refresh and no "updated since" query, because nothing is persisted to refresh.
- **The browse cursor survives tab switches** (`RommBrowsePosition`, `romm_browse_screen.dart:22-48`), keyed by `server|username`.
- **Merging with local ROMs**:
  - The real library is the scanned `user_roms`. RomM games enter it **only by being downloaded** into a configured ROM folder. A debounced rescan (2 s quiet period, max 45 s defer during bulk sync) then indexes the new files (`romm_provider.dart:366-459`).
  - A RomM ROM counts as "already here" by **filename equivalence**. The candidates are `fs_name`, plus `<fs_name>.m3u` and `<stem>.m3u` for multi-file ROMs, compared case-insensitively (`lib/utils/romm_local_matcher.dart`). Lookup is scoped to the local system the RomM platform resolves to.
  - Links (`app_romm_rom_map`) are written in four ways:
    1. On download (`link_source=download`).
    2. When browsing a tile that is already on disk, or during bulk-sync enumeration (`auto`).
    3. By a **manual picker** in the game's settings, Manage tab (`manual`, which is protected from every other writer).
    4. By a **library link pass** under Settings → Tools (`lib/services/romm/romm_library_linker.dart`). It pages every platform at 500 ROMs per page with a 500-page cap (`lib/services/romm/romm_paging.dart`), refuses ambiguous matches, and **never overwrites an existing row**. It used to run automatically 30 s after every connect. That was removed because it was slow (ANRs) and because it **silently enrolled games in save sync without consent** (`sync/providers/romm_provider.dart:3256-3317`).
  - The **search screen** shows local results plus a RomM section. RomM results are paged server-side, filtered by RomM's own `genres`/`companies` vocabulary, and mapped back to local system names (`lib/screens/search_screen/search_screen.dart:186-470`).
- **Platform → system/emulator mapping** (`romm_provider.dart:461-493, 975-1162`): the candidate names are the RomM `slug`, then `fs_slug`, then a **hardcoded alias table** (for example `psx`→`ps1`, `genesis-slash-megadrive`→`genesis`, `arcade`→`mame`). Each candidate is looked up as a local system *folder name*. The result is memoized per platform id. Unsupported platforms stay visible but are sorted last and marked. The classification fails open, so if the local system table can't be read, nothing is marked unsupported. The emulator is then whatever the local system's default or user-selected emulator is. RomM knows nothing about emulators.

### 2.5 ROM download flow

Implemented in `romm_provider.dart:1934-2316`, `romm_service.dart:1455-1611` and `romm_archive_service.dart`.

1. Resolve the local system. Failure gives `noSystemMatch`.
2. Choose the destination folder:
   - Reuse the folder of an existing copy of this ROM.
   - Otherwise reuse an existing platform folder under any alias name in any configured ROM folder.
   - Otherwise create `<romFolder>/<systemFolderName>` in the first writable ROM folder.
   - Writability is checked with a uniquely named probe file. On Android, SAF URIs are mapped to `/storage/...` paths, which needs All Files Access (`:1164-1216, 1332-1380`).
3. `fs_name` comes from the server, so it is validated as a plain safe filename. This prevents path traversal.
4. **Stream** to `<dest>/.romm_download_<romId>/<fs_name>[.zip].part`:
   - Each chunk is awaited to disk before the next read, as backpressure. Without that, a fast network and slow SD card piled gigabytes into memory.
   - Stall timeout: 60 s between chunks. Header timeout: 60 s. There is no total timeout.
   - Cancel is polled every 250 ms.
   - On success the `.part` is renamed. On failure it is deleted.
   - Progress reaches the UI only when the rendered whole-percent value changes, which avoids notify storms.
5. **No resume.** An existing `.part` is deleted at start and no HTTP Range request is used (`romm_service.dart:1482-1486`). A new client could do better here.
6. Fix up the extension by **sniffing magic bytes** (zip/7z/rar), because RomM can stream a folder as a zip without saying so (`romm_archive_service.dart:60-113`).
7. **Install** (`prepareGameDownload`, `:120-175`):
   - If the system launches the archive format directly (zip in its extension list) and the ROM is not a multi-disc playlist case, the archive is moved into place as-is.
   - Otherwise it is extracted, ZIP with `archive` and 7z with `flutter_7zip`, into a per-game folder, or flat when the content is a single self-contained file.
   - Multi-disc sets get an `.m3u` playlist.
   - Extraction is guarded against zip-slip, links, too many entries (250k), absurd declared sizes, oversized playlists, insufficient free space (the download is kept so a retry needs no re-download), and conflicts with files that belong to another game.
   - A `.romm_installed` manifest records the RomM id and the files written, so a re-download can safely replace only its own files (`:873-950`).
   - ScummVM has its own path.
8. Write the `app_romm_rom_map` row using the **indexed name** (the `.m3u` for multi-disc), which is what save sync will key on (`romm_provider.dart:2264-2309`).
9. Import metadata and art in the background (best effort), only when the user has no local art for that game (`hasLocalArt`):
   - The RomM detail fields go into the scraper metadata table: description, genres, companies as developer, players, release date.
   - Media written: box2d (cover), fanarts, wheels (from SS `logo_path`), screenshots, and video (mp4/webm) (`romm_provider.dart:2591-2719, 2812-2875`).
10. **Bulk sync** of a whole platform or collection (`romm_provider.dart:2347-2416`, `romm_bulk_sync.dart`):
    - Enumerates every page (500 per page).
    - Skips files already on disk and links them.
    - Prices the queue per destination volume (count, bytes, free space) and asks the user to confirm.
    - Then downloads 3 at a time.
    - It survives leaving the tab and is cancelled on disconnect.

### 2.6 Save and state sync

#### What is synced

Synced:
- **Battery saves** (`.srm` and similar).
- **Save states** (`.state*`, including RetroArch `.state.auto`).
- **Shared memory cards** (PS2 `.ps2`, Dreamcast `vmu_save*.bin`).
- **Playtime**, through play sessions (§2.7).

Not synced:
- State **thumbnails** (`.png/.jpg/.bmp` next to states). These are explicitly filtered out (`:1494-1499, 1523-1560`).
- Screenshots and settings.

Only **RomM-linked** games are synced. A game without an `app_romm_rom_map` row reports "disabled", not "no save" (`:892-898`). The per-game `cloud_sync_enabled` flag and the per-system JSON `neosync.sync` flag are both honored (`:880-890`).

#### Provider plumbing

- `ISyncProvider` (`lib/sync/i_sync_provider.dart`) is a provider-agnostic interface. Its hooks are `syncGameSavesBeforeLaunch(game, deadline)`, `syncGameSavesAfterClose(game)`, `detectGameSaveFiles(game)` (status only), `fullSync()`, `rebaselineIgnoredDownload`, and `markChangedOnBothSides`.
- `SyncManager` (`lib/sync/sync_manager.dart`) is a registry with **exactly one active save provider**, either NeoSync (the vendor's paid cloud) or RomM. The choice is persisted in config. Signing out of RomM hands ownership back to NeoSync (`releaseIfActive`).
- `RomMSyncProvider` reuses the browse connection (`RommProvider`) and **delegates "where are this game's save files" to NeoSync's path resolver**.
- Stubs `google_drive_provider.dart` and `local_storage_provider.dart` exist but are not registered (dead code).

#### How save files are located, per platform and emulator

- Each system JSON has a `neosync` block with `<os>_sync_folder: ["{SYNC_DIR}"]`. In all 101 systems that have the block, it holds only `{SYNC_DIR}`, which expands to RetroArch's save and state directories. Other placeholders exist: `{RETROARCH_SAVES}`, `{RETROARCH_STATES}`, `{RETROARCH_SYSTEM}`, plus absolute or relative paths (`lib/providers/neosync/neosync_path_resolver.dart:5-165`).
- **RetroArch directories** come from parsing `retroarch.cfg` (`lib/services/retroarch_config_service.dart`):
  - Android probes `/storage/emulated/0/Android/data/com.retroarch{,.aarch64,.ra32}/files/retroarch.cfg`. It often can't read these on modern Android, and then `settingsRead=false`.
  - Linux probes XDG and Flatpak locations.
  - Windows probes known install directories and user-configured paths.
  - macOS probes `~/Library/Application Support/RetroArch` or Documents.
  - It reads `savefile_directory`, `savestate_directory`, `system_directory`, and the `sort_save*_by_core` / `sort_save*_by_content` flags.
- **Standalone emulators are never auto-detected.** The user must configure a **custom save folder per system and emulator, on every device** (`user_custom_save_folders`, `docs/features/neosync.md`). If no folder is configured, nothing syncs for that emulator, and **states are never downloaded for standalone emulators** (`sync/providers/romm_provider.dart:702-718`).
- **Which files belong to a game**:
  - Saves are matched by name with a word boundary against the ROM stem (`neosync_core.dart:1524-1556`). Switch saves match by title id in the path. PS2/DC accept any card file.
  - The RomM provider then tightens the set: it drops thumbnails, files belonging to a longer-named title (`Game` vs `Game [Hack]`), kept backup copies, and files in RetroArch subfolders RetroArch won't actually read for this game (`_readByRetroArch`, `:445-527`).
- **Where downloads are written** is decided *locally*, never from the asset's `emulator` field (`_localSubfolder`, `:1669-1735`; `_downloadTargets`, `:673-752`):
  - If this device already has the file, it is written in place.
  - Otherwise the target is computed from this device's RetroArch sorting settings: content-dir subfolder, then core subfolder. The core name comes from where this game's other saves already live, or failing that from the emulator the game launches with. A regex derives it from emulator names like `RetroArch64 FCEUmm (64-bit)`, giving `FCEUmm` (`retroarch_config_service.dart:179-202`).
  - Shared cards go to RetroArch's `system` dir if the core keeps them there.

#### When sync happens

| Trigger | Mode | Where |
|---|---|---|
| Highlighting a game in a list (600 ms debounce) | **status only**: two GETs, no transfers, drives the cloud badge | `lib/screens/game_screen/my_games_list/launch_flow.dart:33-46`, `sync/providers/romm_provider.dart:2676-2681` |
| **Before launch** | **download-only**, run in parallel with a 2 s UX delay. It first waits up to **5 s** for a still-running return sync of the same game, then has an **8 s** budget (`SyncDeadline`). A late download abandons its write once the deadline passes, re-checked right before each file write. Never blocks the launch. | `lib/utils/game_launch_utils.dart:60-82`, `lib/sync/open_game_return.dart:220-267`, `sync/providers/romm_provider.dart:2406-2415, 2542-2556` |
| **After exit** (2 s after session end, to let the emulator flush) | upload-capable full pass | `lib/services/game/game_session_manager.dart:452-489`, `:2783-2795` |
| NeoStation regains focus on Android while a game may still be open in the emulator | "return sync": upload only, no pulls, at most once per 2 min per game | `lib/sync/open_game_return.dart:43-47, 269-300` |
| **30 s after connecting** (on disconnected→connected transition) | playtime pull, then **pending-upload sweep** (upload only) if RomM is the active provider | `:2904-2912, 3201-3254, 3024-3199` |
| Manual "Sync" (`fullSync`) | same sweep; deliberately not a global pull | `:2893-2902` |

There is **no global background download**. Pulls happen only per game at launch, "where a deadline and a known target make them safe".

#### The per-game algorithm

The algorithm lives in `_syncGame`, `sync/providers/romm_provider.dart:870-1462`. Paraphrased:

1. Bail out unless the game is connected, enabled and linked. Compute `noPulls`: true when this is not a launch pass and the game may still be open in an emulator.
2. Fire `GET /api/saves?rom_id` and `GET /api/states?rom_id` **concurrently**, and locate local files at the same time.
   - If both listings fail, the result is error.
   - If one fails, only the local files of the kind that listed are compared. Otherwise a local file would look missing remotely and get uploaded over a newer server copy (`:914-998`).
3. Clean the remote list: drop kept-copy and backup names and unsafe names (`syncableRemote`), then keep only the newest asset per local name (`latestPerLocalName`).
4. For each local file, find the remote with the same **kind** (save or state) and the same **local name** (after tag stripping). Then:
   - `recorded` is the ledger row for this file path (`app_neo_sync_state`, provider `romm`).
   - `localChanged` is true when there is no record, or local mtime is more than **2 s** past the recorded local mtime (`:1167-1171`).
   - `remoteChanged` is true when the remote `updated_at` is past the recorded cloud timestamp (`:1181`).
   - **No remote match** → upload (create via POST with slot), unless this is a download-only or status pass (`:1173-1179`).
   - **Pull branch**: taken when `remoteChanged && (!localChanged || downloadOnly)`. A pre-launch pass pulls even if the local mtime moved, because RetroArch rewrites `.state.auto` on every exit. Steps (`:1201-1237`):
     1. If the local MD5 equals RomM's `content_hash`, just record "in sync" with no transfer.
     2. If `noPulls`, leave the file for the next launch.
     3. Otherwise download. `_download` has its own guards (below).
   - **Push branch**: taken when `localChanged && !downloadOnly` (`:1238-1340`).
     1. A sweep (`uploadOnly`) never pushes a both-changed file. It defers it to the post-close hook, which is the only pass entitled to "prefer local".
     2. Hash gate: if the server's `content_hash` matches the local MD5, or the local MD5 equals the hash recorded at the last sync, nothing changed. Record and skip. Only the server-hash match advances the recorded cloud timestamp, so a remote change is never marked "seen" by mistake.
     3. **Real conflict** (`remoteChanged` too): `_guardDivergedRemote` (`:1972-2081`).
        - If the server hash equals the recorded hash, there is no conflict.
        - Otherwise the remote bytes are fetched and MD5'd. If they match the recorded or local hash, there is no conflict.
        - Otherwise the remote copy is written next to the local file as `<save>.romm-conflict-<YYYY-MM-DD_HH-MM-SS>`, and then local is uploaded (PUT).
        - If the remote can't be read, the upload is **abandoned** and the file stays pending. It is non-destructive.
        - The user is notified once the upload succeeds (`reportKeptCloudCopy`).
     4. Upload with PUT for an existing asset or POST for a new one, and record (local mtime, server `updated_at`, size, **own** MD5) (`:2277-2324`).
5. Remote-only files → download, unless status-only, upload-only or `noPulls` (`:1353-1372`).
6. **Shared memory cards** (PS2/DC) have extra rules (`:1029-1165, 1343-1397`):
   - The newest copy of a card may sit under *any* game, so `GET /api/saves` (all games, cached 60 s for status checks) is consulted.
   - A card this device has never synced: **the server's card wins**, taken only at launch, and the local card is kept as `.romm-first-<stamp>`. This rule exists so a blank card just created by an emulator on a new device can't overwrite the real one.
   - With no card on the device, the server's cards are placed at launch.
7. **Playtime** sync runs on upload-capable passes only (`:1422-1427`).
8. The resulting status is one of `error`, `cloudOnly`, `localOnly`, `noSaveFound` or `upToDate`, and it stays honest:
   - A failed upload or download is an error, not "local only".
   - A both-changed file deferred by a sweep keeps the game in the failure report.
   - `uploadFailures` (a `ValueListenable`) drives a banner listing games whose saves have not reached the server (`lib/widgets/romm_sync_banner.dart`, `romm_upload_notification_listener.dart`).

#### Download guards

These run per target file in `_download`, `:2340-2657`:

- **Local newer?** If local mtime is more than 2 s past the remote `updated_at`, the target is skipped, *unless* the local bytes still equal the hash recorded at the last sync (the emulator rewrote the same bytes).
- **Core guard for states**: `RetroArchStateSignature` (`lib/sync/retroarch_state_signature.dart`) unwraps RZIP if present, finds the RASTATE `MEM ` block, and compares the first few bytes. These are the core's own magic, for example FCEUmm's versus Mesen's. A remote state from a **different core** never overwrites a local one. An unknown format means "no opinion", so sync proceeds.
- **Changed here?** If the local file differs from the server copy and changed since the last sync (or was never synced), it is **kept** as `<save>.romm-local-<stamp>` before being overwritten, and the user is notified. If it is a symlink, nothing is written. If the copy fails, nothing is written.
- Unchanged shared cards are staged in a single rotating slot `.romm-local-last`.
- At most **3 kept copies per save** (`maxKeptCopiesPerSave`, `lib/utils/kept_save_copy.dart:692`). They are listed in a **Save history** UI (`lib/screens/saves_screen/kept_copies_view.dart`) for restore or delete. Restore is refused while a game runs or a sync is in progress (`lib/sync/kept_save_copies.dart`).
- Deadline re-check right before writing.
- **Failed write rollback**: the original bytes and mtime are restored. If even that fails, the kept copy is committed.
- Afterwards the record stores (new mtime, remote `updated_at`, size, MD5 of the bytes written).

#### The "emulator may still be open" problem on Android

Implemented in `lib/sync/open_game_guard.dart` and `lib/sync/open_game_return.dart`.

An ordinary app on Android cannot tell whether the emulator process still has the game open. NeoStation regaining focus is treated as "session ended", but RetroArch may only be paused behind it. The design:

- Persist, per **emulator package**, the last game launched with it. A launch of another game with that emulator, or a reboot (boot marker), closes the earlier entry.
- While a game "may be open", only the launch pass may download its saves. Other passes upload only.
- When a launch *does* overwrite a save that might be open, record (path, hash before, hash downloaded). Later, check that file:
  - If it holds the **old** bytes again, the emulator ignored the download and wrote its copy back. In that case nothing is uploaded, the ledger is rebaselined so the next launch pulls again, and the user is told to quit the game in the emulator.
  - If the device had unsynced local changes at that time, mark the file "changed on both sides" so the next sync uploads it with the server copy kept.
- The desktop is simpler. The emulator process is polled every 2 s, and the session ends when the process exits (`lib/services/game_launch_manager.dart:170-235`, `lib/services/game/game_launch_service.dart:2242-2276`).

#### Offline behavior

- A saved account shows as connected offline. Uploads that fail leave the ledger untouched, so the file stays "pending".
- The **pending-upload sweep** finds pending files purely from disk and the ledger (no network) and re-runs upload-only passes for those games 30 s after the next connect (`_pendingUpload`, `:3144-3199`).
- Play sessions always go to the outbox first (§2.7).
- Pre-launch sync failures or timeouts never block a launch: the game starts on the local save.

#### Conflict model in one paragraph

There is no device id and no revision. The decision inputs are local mtime against the recorded local mtime (2 s tolerance), remote `updated_at` against the recorded cloud `updated_at`, local MD5 against the recorded MD5, and the server `content_hash` (saves only, non-zip). Policy:
- Before launch the **server wins** (pull), protected by "keep local copy if changed here", the core guard and the deadline.
- After exit **local wins** (push), protected by "back up the remote if it really diverged".
- Sweeps never resolve ties.
- First sync of a shared memory card: the **server wins**.

Every loser is kept on disk as a dated copy, capped at 3, and is restorable from the UI. By contrast, the vendor's own NeoSync backend has true optimistic concurrency (`base_revision` on `/api/v2/files/check` and `/api/v2/upload`, verdicts, server revisions, `lib/services/neosync/neo_sync_service.dart:40-60, 336-860`). RomM offers nothing equivalent, so the RomM provider has to reconstruct it locally.

### 2.7 Playtime sync

Implemented in `lib/services/romm_playtime_service.dart`, `lib/repositories/romm_playtime_repository.dart` and `lib/services/game/game_session_manager.dart:376-512`.

- **Local measurement**: a `PlaytimeMeter` pauses while the device sleeps or the screen is off. Incremental local persistence happens every 10 s, plus crash recovery on Android.
- **Push**: at session end, if the game is RomM-linked and played for at least 5 s, `(rom_id, start, end, duration_ms)` goes into the **outbox table**. No network is involved. The outbox is flushed in batches of 100 when the connection comes up and on upload-capable syncs.
  - Rows the server accepts (created *or* duplicate) are dequeued and added to the ledger `pushed_ms`.
  - Rejected rows are dropped.
  - Failures keep the queue.
- **Pull**: `GET /api/play-sessions?rom_id&start_after=epoch`, throttled to once every 5 min per ROM.
  - Seconds to apply = (sum of remote durations) − (what this device pushed) − (remote time already applied).
  - That amount is added to `user_roms.play_time`, and `last_played` is updated to the newest session end.
  - The ledger exists **because RomM strips `device_id` from sessions pushed with a plain user token**, so the client can't filter out its own sessions.
- On connect, `/api/roms?order_by=last_played&order_dir=desc` gives a short list of ROMs worth pulling. On a 9,899-ROM library it returned 5 (`sync/providers/romm_provider.dart:3375-3446`). Pulls are **not gated** on RomM being the save provider.
- Playtime that predates the link is **not backfilled**, to avoid inventing timestamps.
- Capability detection: a 404 or a post-re-auth 403 on push disables playtime for this connection. A 403 on read disables only pulls (RomM 5.4 `devices.read`) (`romm_service.dart:2253-2286`).

### 2.8 Other RomM data

- **Collections**: read-only browsing of user and virtual collections, plus "download this whole collection". Local collections (`user_collections`) are separate and not synced.
- **Favorites, ratings, notes, settings**: not synced.
- **RetroAchievements**: RomM's `ra_id` and the per-user `ra_progression` (from `/api/users/me`) are shown as badges in the RomM browser (`romm_provider.dart:352-358, 3042`). Downloads copy `ra_id` into the local RA mapping (`:433-441`). NeoStation also has its **own** RA integration: a per-user RA web API key, local ROM hashing including CHD, and a nightly catalogue refresh (`README.md`, `lib/services/retro_achievements_*`). An "achievement of the week" card can locate the game in RomM by title search plus `ra_id` match (`romm_provider.dart:813-858`).
- **Firmware/BIOS**: not implemented, although the scope is requested.
- **Saves tab** (when RomM is the save provider): a game-first inventory of *all* server saves and states with filters and confirmed delete (`lib/screens/saves_screen/romm_saves_content.dart`, `lib/providers/romm_saves_provider.dart`), plus the local kept-copy history.

---

## 3. Emulator launching

### 3.1 Definitions

`assets/systems/<id>.json` holds:
- A `system` block: id, names, folders (aliases), extensions, colors, ScreenScraper/RA ids, the RA hash algorithm, and the multidisc flag.
- An `emulators[]` list. About 1,600 entries across 127 files. Each has `unique_id`, `name`, `default_core` or `default_standalone`, `is_retroachievements_compatible`, and `platforms.{android,windows,linux,macos}`.
- A `neosync` block (save folders per OS, `sync` flag).

The files are updated **OTA** from the GitHub repo's `main` branch with a version gate (`lib/services/systems_update_service.dart`).

### 3.2 Android

- `platforms.android.launch_arguments` is an **`am start`-style string**, for example `-n com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture --es ROM "{file.path}" --es LIBRETRO "snes9x"`. Standalone emulators use `-a android.intent.action.VIEW -d "{file.localuri}" -t <mime>`.
- Dart parses the string into component, action, data, type, extras and flags (`lib/services/launcher_service.dart:380-470`). It is sent over a method channel to `EmulatorLauncher.kt`, which builds the `Intent`.
- Placeholders: `{file.path}` (resolves SAF to a real path), `{file.localuri}` (keeps `content://`), `{file.uri}`, `{file.dir}`, `{file.content}`, and tags such as `{tags.localgameid}`, `{tags.steamappid}`, `{tags.vita_game_id}`.
- **SAF handling**:
  - Single-file ROMs passed as SAF URIs are re-wrapped as NeoStation **FileProvider** URIs with read grants. The receiving emulator then can't guess a writable path, so it keeps saves in its private dir.
  - Playlists and multi-file formats (`.cue/.gdi/.m3u`) keep the SAF URI so sibling files resolve. One hardcoded exception: DuckStation gets a real `file://` path.
  - The per-emulator flag `"keep_saf_uri": true` opts out of re-wrapping (Flycast zip, DraStic). The flag `"m3u_first_disc": true` boots disc 1 for emulators that can't open a playlist over SAF.
  - The maintainers' rule: fix launches in JSON, not Kotlin (`AGENTS.md`).
- **Session end detection** on Android is "app resumed" plus the open-game heuristics (§2.6). Dual-screen devices can launch on the other display and get a native `onGameReturned` callback.
- There is a RetroArch core availability checker (`RetroArchCoreChecker.kt`).

### 3.3 Desktop

- `platforms.<os>` holds `executable` + `args`, for example `retroarch.exe` with `-L snes9x_libretro.dll "{file.path}"`. Optional fields: `launch_mode`, `working_directory`, `launch_via_open` (macOS), and on Linux `flatpak` and `emudeck_launcher`.
- The executable is a user-configured path or comes from discovery of common install locations. The RetroArch core argument is absolutized to the cores dir (`lib/services/game/game_launch_service.dart:829-1110, 1804-2160`).
- `Process.start` launches it, with Linux Flatpak host spawning. The exit is detected via `process.exitCode` plus 2 s polling of the process list (`tasklist`/`pgrep`).

### 3.4 Embedded libretro

None. All emulation is external.

---

## 4. Theming

There are two separate concepts.

1. **UI color themes** (`THEMES.md`, `lib/themes/*`, `lib/providers/theme_provider.dart`):
   - About 21 built-in themes compiled in Dart, for example Dark, Light, OLED, Dracula, Nord, Tokyo Night, Cyberpunk, DMG, 16 Bits and Famicom, plus "System".
   - A theme is Material `ThemeData`, a "custom colors" object (battery, success/warning/error/info), and a `CornerRadii` theme extension (external and internal radius).
   - **User themes** are imported as **JSON** into `<userData>/custom_themes/<id>.json` (`lib/services/custom_theme_service.dart`, `lib/themes/custom_theme.dart`). Two formats are accepted:
     - NeoStation's own format (`"format":"neostation-theme"`) with role-named colors: background, surface, text, border, selection/onSelection, selectedCard, action, button, success, warning, error and info. These come from a web "theme designer".
     - A **daisyUI** palette (`primary`, `base-100`, `base-content`…), with hex or oklch colors.
   - An optional `glass` block (blur 0–2, transparency 0–30, border 0–8) configures **NeoGlass**, the app's frosted-glass panels (`lib/themes/theme_glass.dart`).
   - Duplicate imports are detected by a palette signature.
   - **Only colors, radii and glass are themeable. Layouts, fonts and animations are not.** There is no ES-DE-style layout theme engine.
2. **System Art packs** (formerly also called "themes"):
   - These are per-system card backgrounds and logos, downloaded from the vendor's **NeoAssets** catalogue (`GET https://api.neoassets.dev/api/v1/packs`, `…/packs/{folder}/download`, `lib/services/neo_assets_service.dart`, `lib/providers/neo_assets_provider.dart`).
   - They are cached in the user-data dir.
   - Custom sound effects can be imported too (`lib/services/custom_sfx_import_service.dart`).

---

## 5. Home screen, navigation and UI

### 5.1 Structure

- `AppScreen` is a **tab strip in the header** cycled with LB/RB. In order: Systems, Discovery, Sync (Saves), Achievements, RomM, Settings, Android Apps (`lib/screens/app_screen.dart:54-67`). Some tabs are hidden by default (the Saves tab, for one) and togglable per tab (`lib/utils/nav_tabs.dart`). The header right side shows clock and battery. The **footer** shows contextual button hints ("A Enter", "≡ Settings", "X View Mode"), as in the `docs/screenshots/systems.webp` screenshot.
- **Systems tab**: either a **grid** of square system cards (artwork with a logo footer), which is the default, or a **horizontal carousel** (`my_systems_grid.dart`, `my_systems_carousel.dart`). Aggregate pseudo-systems come first: "All", "Favorites" and "Android" are visible in the screenshot, and collections have their own JSON. A "recent games" card cycles through recently played titles (`widgets/recent_card_cycle.dart`). Both views use a dynamic system background and optional music-synced shader backgrounds.
- **Game views** per system: **list** (the default), **grid** or **carousel** (`lib/screens/game_screen/my_games_list.dart`, `my_games_grid.dart`, `my_games_carousel.dart`).
  - The list view, seen in the `game-list.webp` screenshot, has a narrow vertical **action rail** on the left (back, favorite, random, view mode, sync, download), each with its button glyph.
  - Next to it is a frosted-glass **list panel** with the system logo on top and the game titles below. Favorites carry a heart, and the selection is a filled pill.
  - The rest of the screen is the selected game's **fanart full-bleed** with its **wheel logo**, title and filename, an RA progress chip ("0/125") and a large green "A PLAY" button.
  - List sizes run S, M, L and XL.
- Other screens:
  - **Discovery**: a weekly "storefront"/mosaic of picks scored from genre, rating, playtime, favorites and RA (`lib/services/discovery/discovery_pick_engine.dart`).
  - **Search**: local results plus RomM results.
  - **Collections browser**: reuses the carousel widget.
  - **RomM tab**: a source menu (Collections / Platforms), then a platform or collection list, then a ROM grid or list (X toggles) with download badges.
  - **Game details card** with tabs, and a **game settings dialog** (emulator, scraping, Manage → RomM link).
  - **Secondary screen**: on dual-screen handhelds the bottom display shows touch-only "Now Playing", art, video, RA, and an app dock.

### 5.2 Motion

Durations and curves were taken from the code.

- **Carousel** (`lib/widgets/native_carousel.dart`):
  - A `PageView` with custom physics that lets a fling travel many cards, then **springs** onto the nearest card. Flutter's default caps a fling at one page.
  - D-pad steps animate with **260 ms `easeOutQuart`**.
  - Off-centre cards **scale down and fade** with distance. The defaults are a scale falloff of 0.4 per page (minimum 0.25) and opacity 0.6 − distance (minimum 0.1). An optional `edgePull` pulls the outer cards back toward the centre.
  - The card subtree is built once inside a `RepaintBoundary`, so only the transform reacts to scroll.
  - Pointer input is ignored while an animation is in flight.
  - A "performance mode" setting disables the decorative transforms.
- **Grid selection**: two effects.
  - The selected card lifts to **1.04 scale** on a spring (`package:spring`), taking 280 ms to raise and 320 ms to settle. Only the card being left animates back, so fast navigation leaves no trail (`lib/widgets/spring_selected_card.dart`).
  - A **"gooey"/liquid selector**: a GPU **fragment shader** ring that springs from card to card. Stiffness is 320 at about 0.82 damping, which gives roughly 1% overshoot and settles in about 0.5 s. The size follows on a stiff critically damped spring (`lib/widgets/gooey_selector.dart`, `assets/shaders/gooey_selector.frag`).
  - Grid entry uses **staggered** fade, slide and scale(0.98) animations over 320–360 ms with a 24–32 ms delay per item (`flutter_staggered_animations`).
  - Scroll-to-selection takes 350–500 ms with `easeOutCubic`/`easeOutQuart`.
- **Fanart background** in the list view: an `AnimatedSwitcher` running **512 ms**, `easeOutExpo` in and `easeInCubic` out. It is a **cross-fade plus a slow zoom from 1.0 to 1.1** (`lib/widgets/game_fanart_background.dart:202-213`, `my_games_list.dart:1708-1723`). It is the main "parallax-like" effect. There is no true parallax and there are **no Hero transitions**.
- Dialogs fade in over 220 ms, context menus over 120 ms, and the search route over 180 ms.
- Several delays avoid jank: chrome and achievements panels update after the selection **settles**, with a 150 ms "fast-nav" threshold and 160–280 ms settle delays (`my_games_carousel.dart:165-176`, `my_games_grid.dart:195-208`).
- Other effects: shaders (`gooey_selector`, `fluid`, `stripes`, `music_visualizer`, `music_card_background`, and `gif_player` for animated GIF art), sound effects on navigation (`lib/services/sfx_service.dart`), and background music with a visualizer. `flutter_tilt` is listed in `pubspec.yaml` but no code in `lib/` imports it.

---

## 6. Input

- **Raw events** come from the vendored `gamepads` plugins. The `GamepadEventTranslator` (`lib/utils/gamepad_translator.dart`) normalizes them into one enum: D-pad, ABXY, LB/RB/LT/RT, Start/Select/Home, sticks and stick clicks.
  - Per-device **mapping profiles** are chosen by VID/PID and name (`lib/utils/gamepad_mapping.dart`).
  - Platform quirks are handled. On Android, keycode buttons report press as 0.0 and release as 1.0, so the values are inverted. Duplicate D-pad keycodes are dropped when the pad also reports a hat axis. Linux axis layouts and Windows GameInput keys get their own handling.
  - The "West" face button is resolved per controller family.
- **There is no user-facing button remapping screen.** A/B semantics follow the detected layout.
- **Navigation engine**: `GamepadNavigation` (`lib/utils/gamepad_nav.dart`, 1,750 lines) is a per-screen object with callbacks: up/down/left/right, select, back, favorite, settings, X/Y/West, bumpers, triggers, stick clicks, and **Select-chord modifiers** (Select+A/B/X/Y).
  - Directional throttle is 128 ms.
  - Key repeat starts after 300 ms and repeats every 80 ms, optionally accelerating to 35 ms over 14 repeats.
  - **ES-DE-style letter jump**: after holding a direction for 1.2 s, each repeat jumps a letter, every 360 ms.
  - The shoulder buttons have their own hold and repeat timers.
  - The clock is injectable so tests run instantly.
- **Focus model**: there is **no Flutter `FocusNode` traversal** for the main UI.
  - Each screen owns an integer selection index and drives presentational list, grid or carousel widgets with `selectedIndex`.
  - `GamepadNavigationManager` keeps a **stack of navigation layers**: only the top layer gets input, modal layers can't be displaced, and background routes register beneath the top layer.
  - Every full-screen route must push a layer, or returning from an emulator wakes the wrong screen. This caused a real bug: multiple apps launched from one press (`lib/services/gamepad/gamepad_navigation_manager.dart`, `AGENTS.md`).
- B is the universal back action, including leaving text fields. Keyboard and touch work too: tap, long-press for options, swipe in the carousel.

---

## 7. Metadata and scraping beyond RomM

Metadata comes from several sources.

- **ScreenScraper**: a built-in client with a dev id and password compiled in at build time, plus a user account (`lib/services/screenscraper/*`, `lib/services/screenscraper_service.dart`). It matches by MD5, CRC32 and size (`rom_hasher.dart`), with a concurrency semaphore. Region and language preferences and per-system mapping are supported. Media types are box2d, fanart, wheel, screenshot, video and more, stored in per-system media folders.
- **NeoAssets scraper**: the vendor's own metadata API (`api.neoassets.dev`), using a per-user API key and an app client id/secret. It matches by hash first (a cached fingerprint or the CRC stored in the zip), then by cleaned filename, and as a last resort reads the full file (`lib/services/neoassets_scraper/*`).
- **Steam** scraper for PC shortcuts (`lib/services/steam_scraper_service.dart`).
- **ES-DE import**: reads `gamelists/*.xml` for metadata, favorites and play stats (`lib/services/esde_import_service.dart`).
- **RetroAchievements**: hash matching (per-console algorithms, CHD via native) and a catalogue cache.
- **RomM** as a metadata source: imported on download, and a "rescrape from RomM" action exists (`romm_provider.dart:1681`).
- All sources write to the same `user_screenscraper_metadata` table and the same media folders, so switching provider keeps prior results (`lib/services/metadata_provider_service.dart`).

---

## 8. Weak, unfinished or buggy areas a new project could improve

1. **RomM is a tab, not the library.**
   - The catalog is never mirrored locally. There is no offline browsing of not-yet-downloaded games, no "remote" state in the main Systems and Games views, and covers are kept in memory only. Discovery comments mention a future "RomM merge" (`lib/services/discovery/discovery_pick_engine.dart:12`).
   - The user's goal ("RomM should feel like *the* library") needs a **local mirror** with per-ROM states: remote / downloading / local / linked.
2. **Linking by filename.** Identity is `(romname, system_folder) → rom_id`, matched case-insensitively on file names, with a manual picker as a fallback. Renaming a file breaks the link. No hash-based identity is used. `RommRomFile` parses only id, name and size, even though RomM's ROM-file schema carries CRC/MD5/SHA1 hashes (verify against your server version).
3. **Platform mapping is a hardcoded alias table** keyed by local folder names. Unknown slugs silently become "unsupported".
4. **No download resume.** A `.part` file is deleted on restart and there are no Range requests. Bulk download concurrency is fixed at 3.
5. **Save sync has no server-side concurrency token.** Correctness rests on mtime tolerances, MD5 ledgers and many special cases, and every edge case in the 3,600-line provider is a former bug.
   - **RomM device registration (`/api/devices`, device-bound tokens, `device_id`) is not used.** That is why play sessions need the subtraction ledger and why save assets carry no device attribution.
   - A new client should register a device and check what RomM 5.x offers for save sync (device-aware sync, slots, any "sync" endpoints in newer RomM versions) before rebuilding NeoStation's heuristics.
6. **Save location is RetroArch-centric.**
   - Only `retroarch.cfg` parsing is automatic. On Android it often fails, because the scoped-storage `Android/data` path is unreadable, so the code guesses from folders on disk.
   - Standalone emulators need a **manual custom folder per system and emulator on every device**, and their states are never downloaded.
   - There is no per-emulator knowledge base of save locations and formats. An embedded libretro runner would sidestep all of this by owning the save paths.
7. **Android "is the emulator still running?"** has no good answer. `OpenGameGuard` is a large heuristic: a package → last-game map, a boot marker, and hash re-checks.
8. **Sync triggers are narrow.** Pulls only happen at launch within an 8 s budget. There is no background pull, no prefetch of saves for recently played games, and no "sync all now" that downloads. Upload is opt-in per game via the link row.
9. **Many things are not synced**: favorites, collections (read-only), ratings, notes, emulator and core settings or overrides, controller configs, screenshots (RomM supports them), firmware/BIOS (scope requested, unused). Only one save provider can be active at a time (NeoSync *or* RomM).
10. **Security**:
    - TLS verification is **disabled for all certificates** on the RomM client.
    - The RomM **password is persisted** so the client can re-auth when refresh fails. An API-key-first flow or refresh-only flow would avoid that.
    - Access and refresh tokens sit in SQLite in plaintext. This is a deliberate choice, but still a choice.
11. **Theming is shallow**: colors, radii and glass only. There are no layout or theme packages.
12. **Architecture debt**:
    - Huge files and static singletons.
    - About 199 migrations, and a downgrade wipes the DB.
    - Mixed Spanish and English comments.
    - Dead provider stubs (Google Drive, local storage).
    - Two Flutter engines on dual-screen devices that share state only via SQLite.
    - The pure-Dart tests still need GTK to build.
13. **No user button remapping**, and no iOS support (`AGENTS.md`: "no web, no iOS").

Things it does **well** and worth emulating (designs, not code):
- Distinct error kinds for RomM connect failures.
- Session epochs that prevent cross-server leaks.
- Deadline-bounded pre-launch sync.
- Backpressured streaming downloads.
- Safe archive install with manifests.
- Kept copies instead of destructive overwrites.
- The RetroArch state core-signature guard.
- Playtime outbox and ledger.
- Honest per-game sync status with a failure banner.
- The nav-layer stack for controller focus.
- Settle delays before heavy UI updates.
- JSON-driven emulator definitions with OTA updates.

---

## 9. Design decisions this suggests for the Rust frontend

1. **Library model**: mirror the RomM catalog (platforms, ROMs, covers, collections) into a local DB, refreshed incrementally, or browse live like NeoStation does. For "RomM *is* the library", a mirror with a per-ROM local state is needed. Two things to settle: which RomM query gives an efficient delta, and how deletions on the server are detected.
2. **Identity and linking**: key local copies by RomM `rom_id` plus file hash, recorded at download time and stored next to the files (as NeoStation's `.romm_installed` manifest does), rather than by filename. Decide what happens for ROMs the user already has locally.
3. **Platform → system → emulator mapping**: a data file (shared with emulator definitions and updatable OTA) versus code. NeoStation's JSON-per-system design with OTA updates works well.
4. **Emulation strategy**: external emulators only (NeoStation: intents and processes, heavy per-emulator save-path work), an **embedded libretro core host** (you own save and state paths, playtime and "is it running", which removes most of §2.6's complexity), or both.
5. **Save-sync semantics on RomM**:
   - Use RomM device registration and `device_id`.
   - Use a `slot` name compatible with other clients (`autosave`).
   - Keep one constant `emulator` label.
   - Always PUT existing assets.
   - Decide the conflict policy (server-wins at launch and local-wins at exit with backups, or prompt the user) and the number of kept versions.
   - Decide whether states sync at all, and whether to guard them by core.
6. **When to sync**: pre-launch (with a deadline), post-exit, on app focus, and on a background schedule. On Android, how to know the emulator really exited.
7. **What to sync beyond saves**: play sessions (outbox and ledger, or device-attributed), favorites and collections (needs write scopes), screenshots, firmware download, per-game emulator and core settings, RA (RomM exposes progression).
8. **Auth UX and secret storage**: password grant with refresh versus Client API Token versus a pairing flow. Use the OS keychain plus an encrypted-file fallback (SteamOS has no keyring). Make TLS strict by default, with explicit per-server trust for self-signed certificates.
9. **Downloads**: resumable (Range), concurrency, where files go (ROM-folder layout versus an app-managed library dir), extraction policy (keep zips versus extract, `.m3u` generation), and free-space pre-flight.
10. **UI and input**: controller-first focus stack versus the toolkit's focus system, view modes (grid, carousel, list), motion budget plus a "performance mode", how deep theming goes (colors only versus layouts), and button remapping.
