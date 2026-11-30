# Argosy Launcher: research report

Target: `rommapp/argosy-launcher`, shallow clone at `/home/user/rommapp/argosy-launcher`, head
`98284e0` ("Changelog for v3.1.1", 2026-11-27). App version 3.1.1 (versionCode 389), Room schema v235.

License: **GPL-3.0**. Everything below describes mechanisms in my own words with file citations.
Nothing here is meant to be copied as code.

Path shorthand: `K/` = `app/src/main/kotlin/com/nendo/argosy/`. Line numbers are as of this
checkout and will drift.

---

## 0. TL;DR

- Argosy is a very large (~2,240 main `.kt` files, ~474k lines, plus ~900 test files) Android
  launcher written in Kotlin, Jetpack Compose, Hilt, Room and WorkManager. It is
  controller-first and aimed at handhelds and Android TV, and it treats RomM as its primary
  library.
- **Auth** uses tokens only. It has three ways in: RFC 8628 device-code pairing
  (`/api/auth/device/*`, RomM 5.0+), a short pairing code exchanged for a client token
  (`/api/client-tokens/exchange`), or pasting a token. It never sends a password and never
  refreshes a token: a rejected token means re-pairing. Tokens are stored in plain text
  (DataStore plus a Room `romm_accounts` table). It supports several accounts per device and a
  LAN address with a WAN fallback.
- **Library mirror**: it pages `GET /api/roms` per platform (100 per page, `with_files=true`)
  into Room. A delta pass (`updated_after` with a watermark and 1 h overlap) is allowed only
  within 14 days of a full pass. Deletions are inferred from `/api/roms/identifiers` plus
  `/api/permissions/me`. Images are downscaled into a disk cache.
- **Save sync** is the heart of the app and its most fragile part. Three server protocols
  coexist and are chosen by feature detection:
  1. Legacy: `/api/saves` with slots, `device_id`, `overwrite`, and 409 on device-out-of-sync.
  2. **Negotiate** (RomM ≥ 4.9): `POST /api/sync/negotiate` sends a per-device inventory and
     the server answers upload, download, conflict or no-op.
  3. **Snapshots and channels** (RomM master; detected by a `SAVE_SYNC` block in the
     heartbeat): a git-like model of channels with snapshot heads. A push carries
     `expected_current_id` (compare-and-swap, 409 on mismatch) and a `parent_snapshot_id`.
     Conflicts can be resolved as Mine, Theirs, Branch or Revert. Snapshots can carry the
     auto save-state bank.
- **Local model**: a per-game `save_cache` of versions (content hash plus identity hash, one
  active row, rollback rows) and a `save_sync` ledger per (game, emulator, slot, owner). A
  "Secure Saves" mode (on by default) makes the local cache the authority. Every launch
  (pre-launch pull) and every session end (cache, then push) goes through it. A 6-hour
  WorkManager job and reconnect events run a reconcile. Offline work waits in a Room queue.
- **Save location** for external emulators comes from large per-emulator and per-platform path
  registries, `retroarch.cfg` parsing and per-platform handlers (GCI, PS2 card folders, 3DS,
  Switch profiles, ...). Increasingly it goes through **Sigil**, a shared C library (git
  submodule `rommapp/argosy-sigil`) that the RomM server also imports. Sigil extracts title ids
  and "collects" and "restores" a game's save unit in a neutral format, which allows saves to
  move between emulators.
- **Session end** for external emulators is detected when the launcher regains focus, or by a
  `UsageStats` presence watch (2 s ticks, 3 misses). A foreground service runs a `FileObserver`
  on the save folder during play to cache saves while the game runs.
- The maintainers' own audit (`docs/save-sync-flow.md`) lists dozens of real defects in this
  area. It is the most valuable document in the repo for a new project.

---

## 1. Overall architecture

### 1.1 Gradle modules (`settings.gradle.kts`)

| Module | What it is |
|---|---|
| `:app` | The whole launcher. Package `com.nendo.argosy`, minSdk 26, target/compile 35, Kotlin 2.3, AGP 8.7, Compose BOM 2024.12, TV foundation/material. |
| `:libretrodroid` | A fork of Swordfish's LibretroDroid (package `com.swordfish.libretrodroid`), with a C++ core host, GLES2/3 and **Vulkan** renderers, rcheevos and libadrenotools (custom Adreno drivers) as submodules, plus Oboe audio, a rewind buffer, sensors, microphone and a secondary display output. AGENTS.md calls it "maintainer-locked". |
| `:sigil` | Git submodule `rommapp/argosy-sigil`, Android bindings at `sigil/bindings/android`. Empty in this clone because submodules were not fetched. See section 1.5. |

`.gitmodules` lists `libretrodroid/src/main/cpp/rcheevos` (RetroAchievements),
`libretrodroid/src/main/cpp/libadrenotools` and `sigil`.

### 1.2 Layering and DI

- The layers are `ui/ → domain/ → data/`, with dependencies pointing inward (AGENTS.md
  "Architecture"). `domain/` must not use Compose and should not use the Android framework,
  but it has known debt.
- **Hilt** handles DI. `K/di/DatabaseModule.kt` provides about 75 DAOs, and nearly everything
  else is `@Singleton @Inject constructor`. `dagger.Lazy<>` is used heavily to break the many
  circular dependencies (for example `RomMConnectionManager` takes lazy references to
  `SaveSyncRepository`, `SyncCoordinator` and others; `K/data/remote/romm/RomMConnectionManager.kt:103-113`).
- Each screen has a ViewModel. Past about 500 lines it is split into "delegates", and
  repositories past about 300 lines are split into services, so
  `GameDetailViewModel + delegates/` and `SaveSyncRepository` act as facades.
- Compose stability gets unusual attention: `app/compose_stability_config.conf` declares whole
  packages stable. The build file notes that without it a cold compile takes more than 42
  minutes, and about 12 with it (`app/build.gradle.kts`). This is a warning sign about Compose
  at this scale.

### 1.3 Persistence

- **Room** (`K/data/local/ALauncherDatabase.kt`, version 235, 80 entities). The migration
  registry is in `K/data/local/migrations/` and schemas are exported to `app/schemas/`. The
  entities that matter for RomM:
  - `GameEntity`: one row per RomM rom, plus a `GameUserOverlayEntity` per account for
    rating, status, favourite, play time and the like. Overlay writes are mirrored onto `games`
    columns so list queries stay simple (`docs/romm-sync-rules.md` "User properties from the
    server").
  - `PlatformEntity`, `GameFileEntity` (every file RomM reports), `GameDiscEntity`,
    `CollectionEntity` with membership, `FirmwareEntity`, `DownloadQueueEntity`.
  - Saves: `SaveSyncEntity` (the ledger), `SaveCacheEntity` (local versions),
    `SaveChannelEntity` (named slots), `SnapshotChannelEntity` (what this device holds per
    RomM channel), `SigilSyncStateEntity`, `SaveOwnershipEntity`, `PendingConflictEntity`,
    `PendingSyncQueueEntity`, `StateCacheEntity`, `StateTombstoneEntity`, `PlaySessionEntity`,
    `RomMAccountEntity`.
- **DataStore Preferences** holds settings, split into several repositories under
  `K/data/preferences/`. A long "settings chain" rule in AGENTS.md describes how a setting
  flows from key to UI to consumer. Some keys are scoped per account
  (`AccountScopedPreferenceKeys`); others are deliberately kept global to the device
  (`docs/romm-sync-rules.md` "Account-scoped preference keys").

### 1.4 Background work

- **WorkManager** jobs:
  - `SaveSyncWorker`: every 6 h with a 1 h flex, requires network
    (`K/data/sync/SaveSyncWorker.kt:36-55`). It runs negotiate/reconcile, or the legacy check
    plus queue drain.
  - `AchievementSubmissionWorker` (offline RA unlocks), `RAPatchBackfillWorker`,
    `SocialSyncWorker`, `CheatsSyncWorker`, `CoreUpdateCheckWorker`, `UpdateCheckWorker`,
    `QuayPassCredentialRefreshWorker`.
- **Foreground services**:
  - `GameSessionService`: lives for the length of a play session. It shows a notification,
    watches the save folder, sends the RomM activity heartbeat and runs the presence watch.
  - `DownloadForegroundService` with `DownloadManager`: ROM downloads run in a foreground
    service, not WorkManager.
  - `SyncForegroundService`, `ScreenCaptureService`, `SlotHostService` (built-in game process
    slots).
- Library sync runs through an in-process queue, `PlatformSyncQueue` →
  `SyncLibraryUseCase`, not WorkManager. It shows a persistent progress notification.

### 1.5 `sigil/` (submodule) and `testbed/`

- **Sigil** ("argosy-sigil") is a native library. The docs cite `sigil/src/ps2.c`, so it is
  probably written in C. It is consumed through Android JNI bindings
  (`implementation(project(":sigil"))` in `app/build.gradle.kts`, Kotlin package
  `com.nendo.sigil`). It has two jobs:
  1. **Title id and serial extraction** from ROM images. Per the build-file comment it
     replaced in-tree libchdr, ISO9660 parsing, AES-XTS, ZArchive and the GameCube header
     parser. API calls seen: `Sigil.extract`, `Sigil.platformSlug`.
  2. **Save units**: `Sigil.locateSaves`, `collect`, `restore`, `hashSaves`, `listCard`,
     `listSaveRoot`, `layoutSubdirs`, `saveBase`. Argosy supplies a "layout" (an emulator's
     on-disk convention, for example `dolphin_standalone` or the generic `libretro` with
     `{stem}.srm` and `{stem}.rtc`), a root and file access. Sigil returns a unit as bytes plus
     a shape (SINGLE, MULTI or FOLDER), a content hash and an **identity hash** that ignores
     cartridge-clock companions and similar. It can restore a "neutral" unit into a different
     emulator's layout. See `K/data/sync/platform/SigilSaveHandler.kt`,
     `K/data/sync/CrossEmulatorSaveMigrator.kt` and `docs/save-id-to-path.md`.
  - The **RomM server imports the same library** (`romm/backend/adapters/services/sigil.py`
    does `import sigil`) for scan-time title ids and for snapshot identity hashing. Client and
    server therefore agree on save identity because they run the same code. This matters for
    any new frontend: you either bind Sigil (C, so FFI from Rust is easy; check its license,
    which I could not see) or re-implement its identity rules exactly.
- **testbed/romm**: docker-compose files that run RomM 4.9.2, 5.0.0 and 5.1.0 side by side on
  one read-only library, to diff API response shapes between the versions Argosy supports
  ("latest three minors"). The README records a real finding: root game files report
  `files[].category` as `null` on 4.9 but `"game"` on 5.0+, and `is_top_level` exists only on
  5.0+. It also documents that scans are triggered over socket.io, not REST.
- `.claude/` holds agent skills (save-sync and RA compliance, platform-support verification,
  design tokens, menu patterns). `.takt/` holds an LLM PR-review workflow that CI enforces.
  `AGENTS.md` and `CONTRIBUTING.md` contain the "laws". The project is heavily agent-developed,
  which partly explains its size and documentation style.

### 1.6 Scope (feature sprawl)

Besides RomM games, Argosy also includes:
- a Jellyfin video client and a Navidrome or RomM music player with BGM;
- Steam, GameHub and GameNative launchers;
- an Android app drawer and launcher-replacement duties (HOME intent, dual-screen devices such
  as AYN Thor, LEDs, fan and performance control);
- a social network on `api.argosy.dev`, "QuayPass" (BLE StreetPass-style encounters), netplay,
  Discord presence, speedrun splits, doodles, cheats, and RomM cloud streaming
  (`/api/streaming/*`).

A new project should decide early what not to build.

---

## 2. RomM integration

### 2.1 Connection, auth and tokens

Main files: `K/data/remote/romm/RomMConnectionManager.kt`, `RomMApiFactory.kt`,
`DeviceAuthPoller.kt`, `K/ui/screens/setup/RommSignInDelegate.kt` and
`K/data/repository/RomMAccountRepository.kt`.

**Sign-in flow** (`RommSignInDelegate.kt:126-300`):
1. The user enters an address. A bare host is tried as `http://` first for an IP or
   localhost and `https://` first for a hostname, with the other scheme as fallback
   (`K/util/ServerAddress.kt`).
2. `GET /api/heartbeat`, which needs no auth, probes the address and reads the version.
3. If the server is 5.0 or newer (`RomMCapabilities.DEVICE_AUTH_MIN_VERSION`), the app starts
   **device pairing**:
   - `POST /api/auth/device/init` sends a stable `client_device_identifier` (`argosy-` plus
     ANDROID_ID, else a random UUID), the device name (manufacturer plus model), client and
     version, and the requested scopes (`RomMConnectionManager.kt:61-75`). Scopes cover
     me/platforms/roms/roms.user/assets/firmware/collections/devices read and write, plus
     playlists on newer servers.
   - The UI shows the `user_code` and a verification URL. The user approves it in the RomM
     web UI, and the URL can open in a browser on the device.
   - `pollDeviceAuthUntilResolved` (`DeviceAuthPoller.kt:153-199`) runs the RFC 8628 loop.
     It honours `interval`, adds 5 s on `slow_down` (capped at 30 s), stops on
     `access_denied` or `expired_token`, and tolerates up to 5 consecutive transport errors
     with exponential backoff. The deadline is measured on a monotonic clock.
   - On success it gets `access_token`, `device_id` and `scopes`, plus an `expires_at` that is
     not used.
4. The alternative, or the only option on servers older than 5.0, is a **pairing code**. The
   user generates a short code in RomM, and `POST /api/client-tokens/exchange` turns it into a
   raw client token (`RomMConnectionManager.kt:570-604`). 404 means invalid or expired; 429
   means rate limited.
5. A token can also be pasted directly (`connectWithToken`).
6. Password login is explicitly retired: `.claude/commands/romm-login.md` says "never ...
   username/password (that flow is being retired)".

**Token use and verification**
- Every request carries `Authorization: Bearer <token>` from an OkHttp interceptor
  (`RomMApiFactory.kt:43-52`). Image loads to the same origin get the header through
  `RomMImageAuthInterceptor`.
- The heartbeat is unauthenticated, so "connected" is proven with `GET /api/users/me`
  (`verifiedUser`, `RomMConnectionManager.kt:877-888`). The check is re-run at most once a
  minute.
- **There is no refresh flow.** A rejected token makes the connection read as offline, with a
  "Sign in again" error.

**Storage**
- The token, base URL and device id are kept in DataStore (`SyncPreferencesRepository`,
  key `romm_token`) and in Room `romm_accounts`
  (`K/data/local/entity/RomMAccountEntity.kt`), both **unencrypted**.
- An account row is keyed by the RomM **user id**, not by the token, so re-pairing resumes the
  same account. It has `baseUrl` (WAN), an optional `lanBaseUrl` tried first, `deviceId` and
  `isActive`.
- Multiple accounts on one server are supported. Signing in to a **different** server is
  refused until existing accounts are removed (`requireSameInstance`, :360-372).
- Account switching (`K/data/sync/AccountSwitchCoordinator.kt`) is a resumable state machine.
  It drains the queue as the outgoing user, archives that user's saves, swaps, places the
  incoming user's saves, and blocks launches while a switch marker is set.

**Connectivity**
- `attemptConnection` tries the LAN address and then WAN, each with both scheme variants. It
  probes with a 5 s timeout and serialises behind a mutex (:463-546).
- On failure it retries on a 5/10/20/40/60 s ladder without dropping the "connected" state
  during short drops (`scheduleReconnect`, :301-317).
- A `ConnectivityManager` callback re-evaluates addresses when the network changes.
- `RomMReachability` records the last successful answer, so pre-launch sync can tell "slow
  server" from "no server".
- User CA certificates and client certificates (mTLS) are supported per server
  (`K/data/remote/ssl/`).

**Device registration** (`registerDeviceIfNeeded`, :954-1009)
- On RomM 4.7 or newer, `POST /api/devices` is called with `{name, platform:"android",
  client:"argosy", client_version, sync_mode:"api"}`. The `sync_mode` is set when the server
  is 4.9 or newer.
- The `device_id` is stored. When the client version changes, the app calls
  `PUT /api/devices/{id}` instead. If the server later says the device is unknown, it
  re-registers.
- Device pairing returns a `device_id` directly.
- **The device id is the identity behind all save sync.**

**Capability detection** (`K/data/remote/romm/RomMCapabilities.kt`)
- The app parses `SYSTEM.VERSION` from the heartbeat and compares numeric segments. Debug
  builds treat `"development"` as 9999.
- `MIN_SUPPORTED_VERSION = "4.9.0"`: older servers are warned about but not refused.
- Version gates:
  - Negotiate, play-session ingest, device sync mode and trusted server hashes: 4.9.0.
  - Device auth, screenshot upload, music: 5.0.0.
  - Playlists and track filtering: 5.1.0.
  - Music games and streaming: 5.3.0.
  - Device install (remote push-install): 5.4.0.
- Feature flags from the heartbeat body rather than the version:
  - `METADATA_SOURCES.libretro_api_enabled`
  - `METADATA_SOURCES.steamgriddb_enabled`, which gates cover search
  - **`SAVE_SYNC` present ⇒ snapshots enabled** (`RomMModels.kt:440-456`). The last-seen value
    is remembered per server so offline routing stays consistent
    (`RomMConnectionManager.kt:208-222`).

### 2.2 Endpoint inventory

All routes come from `K/data/remote/romm/RomMApi.kt`. Every one marked "called" has a caller.
"Defined only" means it has no caller in `app/src/main`.

| Method | Path | Used for |
|---|---|---|
| GET | `/api/heartbeat` | Unauthenticated liveness, version and capability flags (`SAVE_SYNC` block ⇒ snapshots). Probes LAN and WAN candidates. |
| POST | `/api/client-tokens/exchange` | Pairing code → long-lived client token. |
| POST | `/api/auth/device/init` | RFC 8628 device authorization start (5.0+). |
| POST | `/api/auth/device/token` | Device-code poll → `access_token`, `device_id`, scopes. |
| GET | `/api/users/me` | Token verification, identity, avatar, RA progression data. |
| GET | `/api/permissions/me` | Hidden platform and rom ids plus `is_admin`; proves that a missing rom was deleted rather than hidden (`RomMVisibilityService.kt`). |
| POST | `/api/users/{id}/ra/refresh` | Ask the server to refresh RetroAchievements progression (at most once a minute). |
| GET | `/api/search/cover?search_term&art_type` | SteamGridDB art search through RomM (only if the server has SGDB). |
| GET | `/api/platforms` | All platforms, each with its firmware list. |
| GET | `/api/platforms/{id}` | One platform, during single-rom sync. |
| GET | `/api/platforms/identifiers` | Platform count, for progress. |
| GET | `/api/roms?platform_ids&order_by=id&order_dir=asc&limit=100&offset&with_char_index=false&with_filter_values=false&with_files=true[&updated_after]` | The library mirror, paged. |
| GET | `/api/roms/identifiers` | Every visible rom id, used for deletion reconciliation (4.7+). |
| GET | `/api/roms/{id}` | Fresh detail: exact file sizes before a download, achievements, `rom_user` (main sibling), screenshots, single-game refresh. |
| GET | `/api/roms/{id}/content/{fileName}[?file_ids=]` | ROM download. Supports `Range` and `If-Range` and forces `Accept-Encoding: identity`. A multi-file rom arrives as a server-built zip. |
| GET | `/api/roms/{fileId}/files/content/{fileName}` | Download one file of a rom: a disc, update, DLC or soundtrack track. |
| PUT | `/api/roms/{id}/props` | User props: rating, difficulty, completion, status, backlogged, now_playing, hidden. |
| GET/PUT | `/api/roms/{romId}/files/{fileId}/progress` | Reading position in a game manual or document. |
| GET | `/api/collections?is_favorite=` | The Favourites collection and user collections. |
| POST | `/api/collections` (multipart `name`, `description`, `?is_favorite`) | Create a collection, including creating Favourites if it is missing. |
| PUT | `/api/collections/{id}` (multipart `rom_ids`) | Replace membership. |
| DELETE | `/api/collections/{id}` | Delete a collection. |
| GET | `/api/collections/virtual?type=collection` | Server "virtual" collections (franchise or series). |
| GET | `/api/collections/smart` | Server smart collections. |
| GET | `/api/saves[?rom_id\|platform_id][&device_id]`, `/api/saves/{id}[?device_id]` | Save listings, legacy path and checks. Each listing includes `device_syncs[]` with `is_current`, `content_hash`, `slot`, `origin_device_id` and `channel_id`. |
| POST | `/api/saves?rom_id&emulator&slot&device_id&overwrite&autocleanup&autocleanup_limit` (multipart `saveFile`[, `screenshotFile`]) | Upload a save. Returns **409** if the device is out of sync. |
| PUT | `/api/saves/{id}[?device_id&slot]` | Replace a save. |
| POST | `/api/saves/delete` | Delete saves by id (user action). |
| GET | `/api/saves/{id}/content[?device_id&optimistic]` | Download save bytes. Argosy sends `optimistic=false` and confirms separately. |
| POST | `/api/saves/{id}/downloaded` `{device_id}` | Tell the server "this device now holds that save". Queued if offline. |
| GET/POST/PUT | `/api/states?rom_id`, `/api/states/{id}` (multipart `stateFile`, `screenshotFile`) | Save states (legacy path). |
| POST | `/api/states/delete` | Delete states. |
| POST | `/api/sync/negotiate` | The negotiate engine (≥ 4.9). See section 2.6. |
| POST | `/api/sync/sessions/{id}/complete` | Close a negotiate session with counts. |
| GET | `/api/sync/sessions[/{id}]` | Defined only. |
| GET | `/api/channels?rom_file_id=` | Snapshot channels for a rom file, each with its `current` snapshot. |
| POST, PATCH, DELETE | `/api/channels[/{id}]` | Create, rename or make public, delete a channel. |
| GET | `/api/snapshots?channel_id&limit&cursor` | A channel's snapshot history (the save timeline UI). |
| GET | `/api/snapshots/{id}?device_id&hold=true` | Read a snapshot and record that this device now holds it. |
| PATCH | `/api/snapshots/{id}` | Pin or make public. |
| POST | `/api/snapshots?device_id` (multipart `manifest`, `save`, `save_screenshot`, `state:<core>:<slot>`, `…:screenshot`) | Push a snapshot. 409 means conflict or a needed hardcore downgrade; 400 lists missing parts; 404 means the parent was not found. |
| POST | `/api/screenshots?rom_id` | Upload screenshots taken during a session. |
| GET | `/api/screenshots/{id}/content` | Gallery images. |
| GET | `/api/firmware/{id}/content/{fileName}` | BIOS download. |
| POST | `/api/play-sessions` `{device_id, sessions[]}` | Batch play-session ingest (≤ 100 per batch). |
| GET | `/api/play-sessions?device_id&start_after&limit&offset` | Pull other devices' sessions, every 15 min. |
| POST/DELETE | `/api/activity/heartbeat` | "Device X is playing rom Y now"; repeated every 30 s, cleared at the end. |
| POST | `/api/devices` | Register a device. |
| GET | `/api/devices` | List devices, used to pull play sessions per device. |
| PUT | `/api/devices/{id}` | Update registration or capabilities (push-install). |
| POST, PUT | `/api/devices/{id}/installs/claim`, `/installs/{requestId}` | Remote "install this game on device X" queue (5.4+). |
| socket.io | `/ws/socket.io`, namespace `/devices`, auth `{token}` | Nudge event `install:queued` (`RomMDeviceSocket.kt`). |
| GET | `/api/music/*`, `/api/streaming/*` | Music library and playlists; RomM cloud-streaming sessions. Out of scope here. |
| GET | absolute `download_path` | `downloadRaw`, for snapshot state bytes and screenshots. |

### 2.3 Library mirroring

Main files: `K/data/remote/romm/RomMLibrarySyncService.kt` (1,860 lines),
`K/domain/usecase/sync/SyncLibraryUseCase.kt`, `docs/romm-sync-optimization.md` and
`docs/romm-sync-rules.md`.

**Triggers**
- On Home init, the app syncs automatically if the last sync is more than 7 days old
  (`K/ui/screens/home/delegates/HomeSyncDelegate.kt:25-61`).
- Otherwise the user triggers "Sync from RomM". Single-platform and single-rom refreshes also
  exist.
- Favourites are re-checked separately, debounced.

**Full pass** (`doSyncLibrary`, :589-762)
- `GET /api/platforms`, retried 3 times. Platform metadata and firmware are upserted.
- For each platform enabled for sync, `syncPlatformRoms` pages `GET /api/roms` with
  `platform_ids`, `limit=100` and `offset`, strictly in sequence under one mutex. It stops on a
  **short page**, not on `total`.
- Each rom maps to a `GameEntity` and to `game_files` rows (`RomMGameFileSync`) covering every
  file, including updates, DLC and soundtrack. Art URLs are queued to `ImageCacheManager`
  rather than fetched inline.
- **Resume checkpoint**: the set of completed platforms is persisted with a 24 h TTL, so an
  interrupted pass skips finished platforms (:655-701).
- At the end it reconciles deletions, recomputes "sibling groups", rebuilds local "virtual
  collections" (genre, game mode), relinks orphaned play sessions and runs one-time data
  repairs.

**Delta pass** (`doSyncLibraryChanges`, :179-270)
- It sends `updated_after = watermark − 1 h` with no platform filter.
- It is allowed only if a full pass completed within the last **14 days** and the sibling
  grouping pass has run (`SyncLibraryUseCase.kt:202-211`). On error it falls back to a full
  pass.
- The watermark only advances when no rom failed.
- Known holes, from the optimisation doc section 3:
  - RomM does not bump `updated_at` when only `rom_files` change.
  - Filter changes need a full pull.
  - Rescans touch every rom.
  - The client has no server clock.

**Client-side filters** (`K/data/preferences/SyncFilterPreferences.kt`,
`K/data/remote/romm/RomMSyncFilter.kt`)
- Region include or exclude lists, and exclusion of beta, proto, demo, hack and unofficial
  roms, parsed from No-Intro style tags.
- The server sends everything and the client drops what it does not want.
- By default nothing is excluded except beta, proto and demo, after an earlier region
  whitelist read like a broken sync.

**Deletion inference** (`docs/romm-sync-rules.md` "A rom missing from a pass is not proof of
deletion"; `docs/romm-sync-optimization.md` section 2)
- A rom the pages returned but the client filtered out is removed.
- A rom never mentioned is removed only if `GET /api/roms/identifiers` also lacks it **and**
  `/api/permissions/me` proves it is not merely hidden from this account.
- Any failure means delete nothing.
- A server-deleted game whose ROM files are still on disk is kept under a negative id
  ("not on RomM").

**Siblings and regional copies** (`docs/romm-sync-rules.md`)
- Every RomM rom is its own game row. Saves are keyed by `rommId`, so USA and JPN copies keep
  separate saves.
- The Library collapses copies into one entry per "sibling group", using RomM's gallery key:
  the first non-null of igdb, ss, moby, ra, hasheous, launchbox, tgdb, flashpoint or steam id,
  plus the platform id.
- Which copy is shown follows this order: a device-local pick, then RomM's `is_main_sibling`,
  then region priority.
- Hacks and translations are classified from filename tags.
- An earlier design that merged siblings broke save attribution (issue #461) and needed a
  large repair migration. **Lesson: one local row per server rom.**

**Payload cost**, measured on a 23,873-rom library (`romm-sync-optimization.md`)
- The full sync is about 383 MiB.
- 45% of it is `merged_ra_metadata`, of which sync reads only the achievement count.
- `with_files=true` triggers a server-side N+1 on `track_meta`. Switch pages took about 6 s
  and led to 502s.
- Offset pagination is not served by an index.
- The doc proposes a dedicated `GET /api/roms/sync` projection with a cursor and tombstones.
  That is a good model for what a new client should ask RomM for.

**Images** (`K/data/cache/ImageCacheManager.kt`, `K/data/remote/romm/RomMApiClient.kt:28-135`)
- Each art slot has an ordered list of candidate URLs:
  - cover: RomM `path_cover_large`, then small, then `url_cover`, then ScreenScraper box2d
  - logo, background (SS fanart, then LaunchBox fanart, then screenshots), box 3D, spine, back
- Files are downloaded to disk, downscaled (covers and box faces 400 px wide, backgrounds
  1,280, logos 1,000) and stored in per-platform folders with `.nomedia`.
- Coil displays them. Caching pauses while a game runs (`holdForPlay`).
- A setting caches all box art and screenshots for offline browsing.
- Provider URLs to ScreenScraper are deliberately not fetched in bulk, to protect RomM's
  ScreenScraper credentials.

**Collections** (`K/data/remote/romm/RomMCollectionSyncService.kt`)
- **Favourites** is a RomM collection flagged `is_favorite`, created if missing.
  - A full favourites sync **merges as a union** of remote and local, then writes the union
    back (:93-129).
  - Single toggles are queued and applied as add or remove (:131-161).
  - The refresh is debounced and compares the collection's `updated_at` with the last sync.
- User collections sync both ways: created locally then pushed, and pulled with
  `rom_ids`.
- RomM **virtual** (`type=collection`, shown as "SERIES") and **smart** collections are
  mirrored read-only.
- Local-only "virtual" categories (genres, game modes) are computed from metadata.
- Collections can be pinned to Home.

**Platforms and emulators**
- RomM platform slugs are normalised through `K/data/platform/PlatformDefinitions.kt`, which
  has canonical slugs, an alias map, extensions and sort order.
- The emulator for a game is resolved **in one place**,
  `K/data/emulator/EmulatorResolver.kt:49-79`:
  1. the per-game override, if installed
  2. the platform default, if installed
  3. either of those as an "ad-hoc" unknown package
  4. the preferred installed emulator for the platform from
     `EmulatorRegistry.recommendedEmulators`, a per-platform ordered list that puts the
     built-in engine first where supported
- The launch and save sync both read from this resolver. The docs insist there is never a
  second precedence chain, because a mismatch puts saves in the wrong folder.

**User props** (`RomMUserPropertyService`, `docs/romm-sync-rules.md`)
- Rating, difficulty, completion, status and hidden are written per account, and a local edit
  that is still queued wins over the server value during a pass.
- Play time is not pushed as a property. It travels as play sessions (section 2.7).

### 2.4 ROM download flow

Main files: `K/domain/usecase/download/DownloadGameUseCase.kt` and
`K/data/download/DownloadManager.kt` (2,466 lines), plus `RomStagingManager.kt`,
`ZipExtractor.kt`, `ArchiveExpansion.kt`, `transfer/*`, `nsz/*` and
`K/data/emulator/M3uManager.kt`.

**Before queueing**
- The use case checks the ROM folder is set, checks whether the game is already present
  (re-discovering files if needed), and checks for a failed extraction that can be retried
  without downloading again.
- It calls `GET /api/roms/{id}` for fresh file sizes and the file list.
- **Multi-disc**: one queue row per disc, via the per-file endpoint
  (`DownloadGameUseCase.kt:208-260`). For psx, saturn, dreamcast and amiga, `M3uManager`
  writes `<folder>.m3u` listing whichever discs are on disk, and the game launches the
  playlist.
- **Multi-file roms** (folder roms) are downloaded as one server-built zip, with `file_ids`
  narrowing the selection, then extracted. A file picker lets the user choose which
  update, DLC or translation files to fetch, and hacks and mods are off by default.
- Variant files (translation, demo, proto, patch) can be launched instead of the base, but a
  session that runs one **skips save sync**, because RomM saves have no per-file target.

**Transfers**
- Resumable: `Range` plus `If-Range` with the validator (ETag or Last-Modified) and a
  checkpoint persisted in the queue row (`transfer/ResumableTransfer.kt`,
  `TransferCheckpoint.kt`).
- `Accept-Encoding: identity` is forced.
- If the request URL changes mid-download, the transfer aborts.
- A minimum-size check rejects error pages saved as ROMs.
- Throttles under thermal pressure (`DownloadThermalManager`) and holds a wakelock.
- Concurrency is user-set, default 1 (`maxConcurrentDownloads`).
- The queue persists in Room and survives restarts.

**Storage planning** (`planStorage`, `DownloadManager.kt:388-460`)
- The app charges the archive bytes **plus** the estimated unpacked bytes to the right volume
  before starting.
- Optionally it **stages** on internal storage: download and extract internally, then move the
  output to the SD card. The staging area has a manifest and phases (DOWNLOADING, EXTRACTING,
  MOVING) so it can resume after a crash.
- When there is not enough space, the download is parked and resumed when space frees.

**Post-processing** (`processDownloadedFile`, :1731-1845)
- Archives are validated and extracted into a game folder, except on platforms where the zip
  is the ROM format.
- Switch files are organised and NSZ/NCZ are decompressed (with in-tree AES-CTR).
- Disc files are organised for M3U.
- Files are renamed by magic bytes when the extension is wrong.
- After download, the title id is extracted with Sigil, and saves for the new game are pulled
  (`syncSavesForNewDownload`).

**Location**
- The user picks a root folder, with a per-platform subfolder that can optionally use RomM's
  `fs_slug` folder names (`K/data/platform/PlatformFolderResolver.kt`).
- Nothing falls back to app-private storage.
- File access uses MANAGE_EXTERNAL_STORAGE plus a "FileAccessLayer", with a DocumentsContract
  fallback for `Android/data`. A user-picked SAF tree is deliberately never used (AGENTS.md
  "File access").

**Deletion and space**
- "Delete download" removes ROM files. The doc says it keeps saves and states the server does
  not hold.
- Settings has a per-platform storage breakdown by base, updates, DLC, hacks and soundtrack
  (`GameStorageBreakdownUseCase`).
- Orphaned files are tracked.
- Remote install: RomM can push "install game X" to a device over socket.io plus the claim
  endpoint (`K/data/install/PushInstallCoordinator.kt`).

### 2.5 What is synced, and the local save model

| Item | How |
|---|---|
| SRAM / battery saves (all emulators) | Legacy `/api/saves`, negotiate, or a snapshot `save` part. |
| Save states | External emulators: `/api/states` (legacy), uploaded at session end by `StateCacheManager.uploadStateToRomM`. Built-in engine on snapshot servers: the **auto** state rides inside the snapshot as `state:<core>:auto`, and the whole state bank is restored with a snapshot. |
| Save screenshots | Attached to save and state uploads. Snapshot `save_screenshot` / `…:screenshot`. |
| Session screenshots | `POST /api/screenshots` (5.0+), opt-in. |
| Play time and sessions | `POST /api/play-sessions`; other devices' sessions pulled and folded into local totals. Live "now playing" through `/api/activity/heartbeat`. |
| Favourites, collections, ratings, status, hidden | Collections API and `PUT /roms/{id}/props`, through the offline queue. |
| Manual reading progress | `/roms/{id}/files/{fileId}/progress`. |
| RetroAchievements | Unlocks go to retroachievements.org directly (`K/data/remote/ra/RAApi.kt`, `dorequest.php`) through rcheevos, with an offline submission queue. Achievement lists and earned state are *read* from RomM (`merged_ra_metadata`, user RA progression) and refreshed with `/users/{id}/ra/refresh`. |
| Firmware / BIOS | Downloaded from RomM per platform and distributed to emulator BIOS folders (`K/data/repository/BiosRepository.kt`, `BiosPathRegistry.kt`). |
| Emulator settings / core options / input maps / launcher settings | **Not synced** to RomM. There is a manual settings export and import to a file (`K/data/preferences/SettingsBackupRepository.kt`, Settings › About), and Argosy keeps local backups of emulator config files it edits (`K/data/emulator/config/ConfigBackupStore.kt`). |
| Play-session upload trigger | At session end, `SocialRepository.syncPlaySessions` → `PlaySessionBackfill.uploadThenPull` (`K/data/social/SocialRepository.kt:858-863`). Also runs once after the first connect, and on demand. |

**Local tables** (see `K/data/local/entity/SaveCacheEntity.kt` and `SaveSyncEntity.kt`)

- **`save_cache`** is a version history per game and owner. Each row holds:
  - the cached bytes (a file under the cache dir, a zip for multi-file units)
  - a `contentHash` (exactly the bytes) and an `identityHash` (Sigil identity, ignoring RTC or
    clock companions)
  - `channelName` (slot), `isHardcore`, `isLocked`, `note`, `isRollback` (a backup taken before
    an overwrite)
  - `needsRemoteSync` (dirty) and `rommSaveId`
  - exactly one row with `isActive`, which is enforced in code
  - `activeSaveApplied` (placed but not yet played; reset at boot)
  - `pendingDeviceSyncSaveId` (an acknowledgement owed to the server)
  - `saveFormat`: `neutral` for a Sigil unit, `native` for the emulator's own files
  - Pruning keeps `saveCacheLimit` rows (default 10) and never prunes active, dirty, locked,
    hardcore or server-linked rows (`SaveCacheManager.kt:1178-1220`).
- **`save_sync`** is a ledger per (game, emulator, channel, owner), unique. It holds:
  - `rommSaveId`, `localSavePath`, `serverUpdatedAt`, `syncStatus` (SYNCED, LOCAL_NEWER,
    SERVER_NEWER, CONFLICT, ...)
  - **`lastUploadedHash`**, the server-reported hash, and `localContentHash` /
    `localIdentityHash` in local hash space
  - `lastSyncDeviceId` / name
  - `userSelectedRestorePoint`, a flag meaning the user pinned an older version
- **Slots / channels**:
  - `"autosave"` is the default slot. `null` and the legacy `"argosy-latest"` are folded into
    it (`SaveSyncApiClient.syncKeyOf`, :619-624).
  - Named slots ("channels") are user-created save slots, mapped to the RomM `slot` field
    (legacy and negotiate) or to a snapshot channel label (`"default"` is the autosave
    channel; `K/data/sync/snapshot/SnapshotChannels.kt`).
  - Autosave uploads ask the server to auto-clean, keeping 10 (`autocleanup_limit`).
  - Upload file names are `<rom base name>.<ext>` for autosave, `<channel>.<ext>` otherwise,
    and `.zip` for folders.
- **Hashing** (`K/data/sync/SaveArchiver.kt:935-1060`):
  - MD5 of a plain file.
  - For a zip or folder: MD5 of the sorted `"<entry path>:<md5>"` lines joined by newlines.
    This is meant to match RomM's server-side zip hash, and the uploader logs a
    `HASH-MISMATCH` warning when it does not (`SaveUploader.kt:403-405`).
- **Hardcore marker**: for RetroAchievements hardcore saves, Argosy appends a binary trailer
  (`{"h":true,"v":1}`, a little-endian length, then the magic `ARGOSY\x01\x00`) to the
  *uploaded* bytes (`SaveArchiver.kt:1101-1125`).
  - On download, a hardcore save that would overwrite a casual one prompts "keep hardcore /
    downgrade to casual / keep local".
  - The snapshot API has a first-class `is_hardcore` and `approve_hardcore_downgrade` instead.

### 2.6 Save sync: mechanisms in detail (highest priority)

#### 2.6.1 Which protocol is used

- `SaveSyncStrategySelector.current()` (`K/data/sync/strategy/SaveSyncStrategySelector.kt:14`)
  picks **negotiate** if the server supports it and does **not** support snapshots. Otherwise
  it picks "legacy", which does nothing for reconcile.
- Separately, `SnapshotSyncRouter`
  (`K/data/sync/snapshot/SnapshotSyncRouter.kt`) intercepts every pre-launch, upload and
  download for any game with a `rommId` when snapshots are supported.
- So the three generations are:
  1. snapshot server: snapshot engine;
  2. 4.9+ without snapshots: negotiate for planning, legacy endpoints for transfer;
  3. older: legacy timestamp logic.

#### 2.6.2 When sync runs

| Trigger | What happens | Where |
|---|---|---|
| **Pre-launch** (every launch through the normal path) | 1) cross-emulator migration (always, even offline) → 2) is sync enabled, does the game have a `rommId`, can the emulator be synced? → 3) wait up to **5 s** for the server; if it keeps answering, wait longer, else launch offline → 4) state sync and save sync in parallel → 5) act on the result (download, conflict dialog, launch). | `K/domain/usecase/game/LaunchWithSyncUseCase.kt:192-341` (budget at :134-147) |
| **During play** (external emulators) | `GameSessionService` puts `FileObserver`s on the save folder (CLOSE_WRITE, MOVED_TO, CREATE, MODIFY). After a 250 ms debounce it **caches** the save as a dirty `save_cache` row and makes it active, replacing the previous mid-game row. It shows a small "save detected" overlay and takes a screenshot. **No upload mid-session.** | `K/data/emulator/GameSessionService.kt:380-560` |
| **During play** (built-in) | SRAM is flushed every **30 s** if its hash changed, on low battery, on pause and on quit. A watcher reports new writes every 5 s. "Quit" caches the save synchronously before tearing down the core, in case the OS kills the process. | `K/libretro/LibretroActivity.kt:2759-2810`, `K/libretro/SaveStateManager.kt:537-600`, `PlaySessionTracker.cacheCurrentSessionForQuit` (:1100) |
| **Session end** | Records play time, uploads the play session, queues screenshots, syncs states, then `finalizeSave` (cache disk → push, or queue → surface conflict). | `K/data/emulator/PlaySessionTracker.kt:783-925`, `K/ui/screens/common/SessionEndCoordinator.kt:116-202` |
| **Orphan recovery** | The active session is persisted in DataStore at start. If the app died mid-session, the next launch recovers and runs the save work. | `PlaySessionTracker.checkOrphanedSession` (:319) |
| **Reconnect** | `reconcileAfterReconnect`, with a 2 min cooldown. | `K/data/sync/SyncCoordinator.kt:106-118` |
| **Periodic** | WorkManager every 6 h: `reconcileAll` (negotiate) or the legacy check plus queue drain. | `SaveSyncWorker.kt` |
| **Manual** | Save Sync screen, a "force save check", per-game resolve, history restore. | `K/ui/screens/savesync/`, `savetimeline/` |
| **After a ROM download** | Pull the server's saves for the new game. | `SaveSyncRepository.syncSavesForNewDownload` |

`reconcileAll` (`SyncCoordinator.kt:120-177`):
1. Skips while an account switch is running.
2. Drains the queue.
3. Applies a 5 min negotiate cooldown.
4. With Secure Saves off, first scans emulator folders for changed saves and states and
   queues them.
5. Builds the inventory and negotiates.
6. Applies each operation through `ReconcileEffectApplier`. Null-slot (legacy archived) and
   `state_`-slot operations are skipped.

#### 2.6.3 Pre-launch decision (`SaveSyncRepository.preLaunchSyncForGame`, `K/data/repository/SaveSyncRepository.kt:371-521`)

1. **No device id** (pre-4.7 server) → `NoConnection`, and the game launches local.
2. Wait for any pending session end or recovery (`SaveRecoveryGate.awaitSettled`).
3. **Disk against active** (`SaveSyncOrchestrator.checkDiskAgainstActive`, with the verdict
   from `ActiveSaveDiskJudge`, `K/data/repository/ActiveSaveDiskJudge.kt`). The disk is hashed
   and compared with the active cached version:
   - It matches any known form of the version → leave it.
   - It equals a **newer dirty** cache row → that row becomes active. This is progress, not
     drift.
   - It differs and **Secure Saves is on** (default) → back up the disk bytes as a rollback
     row, then write the active version back. The cache is the authority, which protects
     against something outside Argosy changing the save.
   - It differs and Secure Saves is **off** → **adopt** the disk as a new dirty version,
     unless the file is claimed by another account (`Foreign`).
   - **Unreadable is never treated as absent.** An unreadable folder makes the app skip the
     server decision and launch local.
4. If the user pinned an older version (`userSelectedRestorePoint`) → launch local and pull
   nothing.
5. **Snapshot server** → `SnapshotSyncEngine.sync` (section 2.6.5).
6. **Negotiate server** (`negotiatePreLaunch`, :478-521):
   - Build the inventory for this game only and call negotiate with `rom_ids=[romId]`. Scoping
     matters: without `rom_ids` the server returns every unpaired head in the library as a
     download.
   - Act on the operation for this slot:
     - `download` → download, or a conflict prompt if the local row is already flagged as
       conflicting
     - `conflict` → prompt
     - `upload` → queue the upload, then launch
     - `no_op` → launch
   - Negotiate failure is treated as **unknown**, never as "no saves" (this rule is in
     `SaveSyncStrategy.kt` KDoc).
7. **Legacy**:
   - `GET /api/saves?rom_id&device_id`, newest save in the slot.
   - The server is "newer" unless the server hash equals the last uploaded hash **or** this
     device's `device_syncs` entry has `is_current=true` (:453-457).
   - Combined with the local dirty flag, this gives `ServerIsNewer` (download), `LocalModified`
     (prompt) or `LocalIsNewer`.

After a download, if the built-in engine's auto-resume state is **older** than the downloaded
save, that state is deleted, so the game does not resume into stale progress
(`LaunchWithSyncUseCase.kt:159-183`). This is a subtle and important rule: **saves and
auto-states must not disagree.**

#### 2.6.4 Upload (`K/data/repository/SaveUploader.kt:58-460`)

1. Resolve the emulator and core. The server's `emulator` field is the libretro **core id**
   for RetroArch and built-in, and the emulator id otherwise (`EmulatorRegistry.toServerEmulator`).
2. Find the save path: the cached path, else discovery (section 2.6.7).
3. Let the platform handler prepare the upload (raw file, zip of a folder, GCI bundle, or a
   Sigil unit). Reject files of 100 bytes or less (empty saves).
4. Append the hardcore trailer if needed, then hash.
5. **Skip** if the hash equals `localContentHash`, or the Sigil identity is unchanged (:240-275).
6. **Skip** if the bytes equal the server head's `content_hash`. This only applies on 4.9+,
   where the server hash is trusted (:292-310).
7. Legacy only, when there is no device id: a timestamp conflict check, server newer than
   local mtime means conflict (`K/data/repository/ConflictDetector.kt:48-80`).
8. `POST /api/saves?rom_id&emulator&device_id&overwrite=<force>&slot&autocleanup…`.
   - **409** means the server's device-sync tracking says this device is behind. It becomes a
     `Conflict` result carrying both timestamps, both hashes and the other device's name, taken
     from the latest `device_syncs` entry that is not this device (`ConflictDetector.kt:25-31`).
   - On success the ledger records `rommSaveId`, the server timestamp, `lastUploadedHash` (the
     server's hash), the local hashes and the origin device. The cache rows are reconciled.
9. Offline or failed uploads go to `pending_sync_queue`. Rows are pinned to a `save_cache` id
   so the bytes captured at enqueue time are what get sent. The queue drains in priority order
   (saves, then states, then properties), 750 ms apart. Dirty cache rows are pushed by
   `processDirtySaveCaches`. Queued work is bound to the owning account and drained with that
   account's token even after a switch (`SyncCoordinator.routeForOwner`).

#### 2.6.5 Snapshot engine (newest; `K/data/sync/snapshot/`)

**Concepts** (RomM-side model)
- A **channel** belongs to a `rom_file_id`, not a rom. It has a label (`"default"` or a slot
  name), `is_hardcore`, `is_public`, and a `current` snapshot.
- A **snapshot** has an id, a `digest`, `parent_snapshot_id`, a `kind` (`branch` or
  `archival`), the device, an optional `save` (`content_hash`, `identity_hash`, `shape`,
  `format`), optional `states[core][slot]` and a thumbnail.
- Channels can be public, which suggests sharing saves.

**Local "held" pointer** (`SnapshotChannelEntity`)
- Per (owner, game, label) the device stores the channel id, the `heldSnapshotId` (what this
  device last pushed or applied) with its save hashes, and `heldByChoice` (the user restored an
  older snapshot on purpose).

**Decide table** (`K/data/sync/snapshot/SnapshotDecision.kt:25-51`), a pure function of held,
current and local:
- There is no current on the server: push if local exists, else nothing.
- Nothing is held (first sync on this device):
  - no local → download current
  - local equals current (by identity **or** content hash) → **adopt** (record as held, no
    transfer)
  - otherwise → **conflict**
- Held equals current: push if local is dirty relative to held, else nothing. A missing local
  save is refilled by downloading; **an absent save is never pushed as a deletion.**
- Held is by choice (the user restored an old snapshot): keep it while clean; once played on,
  push it on top of current.
- Held is not current and local is dirty → **conflict**. Held is not current and local is
  clean → **download** current.

**Push** (`SnapshotSyncEngine.push`, :466-530, and `SnapshotPusher.kt`)
- One multipart `POST /api/snapshots?device_id`. The manifest carries:
  - `rom_file_id`, `channel_id` (a client-generated UUID for a new channel, plus `label`)
  - **`expected_current_id`**, a compare-and-swap against the server head
  - `parent_snapshot_id`
  - `save:{hash, shape, format}` and `is_hardcore`
  - the emulator stamp
  - for the built-in engine, the auto state's hash per core
- Bytes the server already has are not re-sent. If the server answers 400 with
  `missing: [...]`, the missing parts are re-sent once.
- **409** means either a conflict (with the current id) or `hardcore_downgrade`. 404 "Parent
  snapshot not found" means retry without a parent.
- Pushes run under a **per-game mutex** (:290-292).

**Apply**
- `GET /api/snapshots/{id}?device_id&hold=true` records server-side that this device holds the
  snapshot.
- The state bank is staged in a temp folder first. States written by a different core are
  rejected using known header magic (`K/libretro/LibretroStateFormat.kt`).
- The save is placed through the common downloader. The states are then committed, and the
  placed cache row is activated.

**Conflict resolution** (`K/domain/usecase/savechannel/ResolveSnapshotConflictUseCase.kt`):
- **Mine**: push local on top of current. No history is rewritten.
- **Theirs**: apply current.
- **Revert**: re-apply the snapshot this device held.
- **Branch**: push local as the first snapshot of a **new channel**, labelled
  `<Device Model> <date>`, forked from the held snapshot, and switch the game to that channel.

**Offline chain** (`pushCached`, :246-268)
- Each cached version made offline is pushed in order. The first expects the current
  snapshot (when the user chose to keep local) and each later one expects the previous push.
  The chain stops at the first conflict.

**UI**
- A save **timeline** screen draws channels as lanes and snapshots as nodes, with fork edges
  for branches (`K/ui/screens/savetimeline/`).
- Snapshots can be pinned or made public.

#### 2.6.6 Negotiate engine (≥ 4.9; `K/data/sync/strategy/NegotiatorSaveSyncStrategy.kt`, `K/data/sync/NegotiateInventory.kt`)

- **Request**: `{device_id, saves:[{rom_id, file_name, slot, emulator, content_hash,
  updated_at, file_size_bytes}], rom_ids?, restore_unlisted:true}`.
- **Response**: `session_id`, `operations[]` (action, rom_id, save_id, slot, emulator,
  reason, `server_updated_at`, `server_content_hash`) and totals.
- Operations are reduced to the newest per (rom, slot), with conflict taking precedence over
  download, upload and no-op (:146-150).
- The session is closed with `/complete`. A 4xx closes it locally; a 5xx keeps it for a retry.
- **Inventory honesty** is the hard part (`NegotiateInventory.kt:30-120`):
  - If the active cached version is unchanged since the last transfer, it reports that
    transfer's **server** hash and server timestamp.
  - If the version is new, it reports the version's own hash and its cache time.
  - If there is no cached version, it reports the disk mtime, and the hash it sends is still
    the stored `lastUploadedHash`. The docs flag this as a defect.
- The docs describe RomM 5.3.1's decision rule (`docs/save-sync-flow.md` "Negotiate on
  released RomM"):
  - equal hashes → no-op
  - otherwise, with per-device history, compare `client_updated_at` and the server
    `updated_at` against the device's `last_synced_at`
  - without history, **the newer timestamp wins**
- Server improvements the docs ask RomM for:
  - S2: a compare-and-swap upload
  - S3: return "conflict" when there is no pairing
  - S5: a hardcore qualifier
- `ConflictAutoResolver` (`K/data/sync/strategy/ConflictAutoResolver.kt:21-67`)
  auto-resolves server "conflicts" using four rules:
  1. the user just restored a version → keep local
  2. an upload is queued → keep local
  3. the local hash equals the anchor but the server moved → keep server
  4. the server equals the anchor but local moved → keep local
  
  It is a three-way merge base check (anchor = last transfer).

#### 2.6.7 Locating saves per emulator

The registries and resolvers involved:
- **Registries**:
  - `K/data/emulator/SavePathRegistry.kt` (1,184 lines): per emulator, and per (emulator,
    platform) for multi-platform emulators, it lists default paths with tokens (`{extStorage}`,
    `{core}`, `{builtinSaves}`), extensions and flags. The flags include `usesCore`,
    `usesFolderBasedSaves`, `usesGameIdSubfolder`, `usesSharedMemoryCard`, `usesGciFormat`,
    `savesBesideRom` and `requiresRoot`.
  - `StatePathRegistry.kt` covers save states and `BiosPathRegistry.kt` covers firmware.
  - Users can override paths per emulator, per platform or per game. `SavePathAuthority`
    takes the platform as a required argument after bug #380, where the Wii row showed the
    GameCube path.
- **RetroArch**: `K/data/emulator/RetroArchConfigParser.kt` finds the active `retroarch.cfg`
  (several candidate locations per package) and reads `savefile_directory`,
  `savefiles_in_content_dir`, `sort_savefiles_enable`, `sort_savefiles_by_content_enable` and
  their state equivalents. The save is `<base>/[<content dir>/][<core dir>/]<rom name>.srm`.
  The core folder is the libretro `corename`, not the core id
  (`docs/save-id-to-path.md` "Save states are a peer subsystem").
- **Title-id platforms**: 3DS, PS2, PSP, Vita, Wii, Wii U, GameCube, Switch, PS3, Xbox, Xbox 360
  and Dreamcast use per-platform handlers in `K/data/sync/platform/`.
  - A ROM is read with **Sigil** to get a `title_id` and a `save_id` with a usage
    (FOLDER_EXACT, FOLDER_PREFIX, FILE_EXACT, FILE_PREFIX or FOLDER_SPLIT), and the handler
    maps it to a path. `docs/save-id-to-path.md` documents every platform, for example:
    - 3DS: title `data` plus `extdata` as one unit
    - PS2: one game's folders on a memory card
    - GameCube: every `.gci` whose game code matches
    - Switch: a profile-UUID folder
  - Archives have named roots that must match on restore. Changing the archive shape
    invalidates every save already on the server.
- **Built-in engine**: `{builtinSaves}/<platform>/<rom>.srm` by default, or beside the ROM, or
  a per-game folder (`K/data/emulator/BuiltinSaveBase.kt`).
- **Shared folders**: discovery never searches a shared folder by game title. A title such as
  "Mario Kart DS" is a prefix of every regional file name, so a rom-name miss means "no save"
  ("Known limitation", `save-id-to-path.md`).
- **Cross-emulator moves** (`K/data/sync/CrossEmulatorSaveMigrator.kt` and
  `docs/save-sync-flow.md` "Cross-emulator save migration"): if the active save was written by
  a different emulator than the one about to launch, the app converts it through a Sigil
  neutral unit into the target layout before launch. It takes a rollback first and never
  adopts another account's file.
- **Storage access**: Android 11+ blocks direct `File` I/O to `Android/data` even with Manage
  Storage, so the "FileAccessLayer" falls back to DocumentsContract, with root and Shizuku
  tiers. "Unreadable" is a first-class state that blocks writes (AGENTS.md "File access").

#### 2.6.8 Conflict handling summary

- **Detection**:
  - legacy: 409 from the server, plus timestamp checks when there is no device id
  - negotiate: a server `conflict`, or a download onto a locally dirty slot
  - snapshots: the decide table or a 409 on compare-and-swap
- **Identity**: the device id. The server tracks `device_syncs[].is_current` and
  `last_synced_at` per save, and the client acknowledges downloads with
  `POST /saves/{id}/downloaded`.
- **User prompts** (`K/ui/conflict/SaveConflictPrompts.kt`):
  - A session-end conflict prompt shows game, local and server timestamps and the device name.
    Its choices are keep local, keep server, skip, plus Branch and Revert on snapshot servers.
  - A background conflict prompt handles conflicts the queue drain parked. Since the doc's
    phase 6 these are stored in `pending_conflicts` and answered by id.
  - A pre-launch "LocalModified" prompt.
  - The **safe default** is the non-destructive option, and before any download replaces bytes
    that are not already a cached version, those bytes are cached first
    (`SaveCacheManager.protectBeforeOverwrite`; `docs/save-sync-flow.md` "Settled decisions").
- **Hardcore downgrade** is its own conflict type.

#### 2.6.9 Offline handling

- Pre-launch never blocks for long. The 5 s budget is extended only while the server is
  answering.
- Every local change becomes a cached version marked dirty, and queue rows pin cache ids.
- Snapshot servers get an ordered offline-chain push.
- Download acknowledgements are queued (`pendingDeviceSyncSaveId`) and flushed later.
- With no network, launches simply run locally. The cache remains the authority, and sync
  happens on the next reconcile, reconnect or launch.

#### 2.6.10 The maintainers' own audit (read `docs/save-sync-flow.md` in full)

This audit, dated 2026-10-02 and "not proven against live data", lists real failure modes. It
is effectively a checklist for a new design.

**Choosing the active save**
- More than ten code paths choose "the active or latest save" independently, and they can
  disagree.
- The "latest" slot had three identities: null, `"autosave"` and `"argosy-latest"`.
- Two flags both mean "the user chose this version".

**Ledger and hashes**
- `lastUploadedHash` was overwritten with the server's current hash on **every fetch**. As a
  result, a server change was later read as "already synced", and there were false or missed
  conflicts.
- Four different disk hashers existed. The PS2 path hashed the whole memory card and could
  never match.

**Session end**
- Session end lost work: dirty flags were cleared before caching, a cache failure meant no
  upload, and a conflict was only held in memory.
- Five separate writers could put bytes onto the live save, with different backup, verify and
  activate behaviour.

**GameCube and emulator detection**
- GameCube had a spec–code mismatch: only the first `.gci` was found, and the cache hash and
  upload hash never matched.
- Some launch paths (disc picker, crash relaunch, netplay, deep links) skipped pre-launch sync.
- The presence watch could end a built-in session early.

**Target design (revision 2)**
- One per-game lock.
- One unit locator and one hasher, giving a content hash plus an identity hash.
- Slot keys with hardcore as a separate key.
- One active-version accessor with a persistent `pinned` flag and a transient `placed` flag.
- A ledger keyed by (game, owner, slot, hardcore) holding the server hash and the local
  identity hash.
- A pure decision function.
- One writer that always backs up first.
- Durable session end: clear dirty only after an upload succeeds or is queued, and store
  conflicts.
- Every launch path goes through pre-launch.
- "Unknown server state blocks every server action."
- "Argosy never compares its own timestamps": negotiate decides from honest inputs.

### 2.7 Play time and sessions

- `PlaySessionTracker` records active play time: screen-on time only, with screen-off time
  counted as standby. For the built-in engine it uses a foreground clock that pauses on
  pause.
- Sessions are stored locally and uploaded in batches through `RomMPlaySessionUploader`. Each
  row is stamped with the server id it was given, so it is never sent again.
- `PlaySessionPull` lists the user's devices and pulls each **other** device's sessions since
  the latest one already held, every 15 min (`PlaySessionPullScheduler.kt`).
  `RemotePlayTimeFolder` adds them to per-game totals once.
- A RomM game with no status yet is marked "incomplete" in RomM after a session of 20 s or
  more (`PlaySessionTracker.markGameIncompleteIfNeeded`).
- While playing, `RomMActivityReporter` posts `activity/heartbeat` every 30 s, which the server
  keeps for 90 s.

---

## 3. libretrodroid and the embedded emulator

- **Core acquisition** (`K/libretro/LibretroCoreManager.kt`, `LibretroBuildbot.kt`)
  - Cores are downloaded on demand from `buildbot.libretro.com/nightly/android/latest/<abi>`.
    The ABI follows the **process** bitness.
  - Downloads are checked to be ELF and hashed. Version history is kept with rollback and the
    option to block a version.
  - `CoreUpdateCheckWorker` compares the buildbot's Last-Modified time.
  - `LibretroCoreRegistry.kt` maps platforms to cores with defaults.
  - For netplay, the guest must match the host's core hash.
- **Hosting**
  - `K/libretro/LibretroActivity.kt` (4,622 lines) hosts libretrodroid's `GLRetroView`
    (GLES or Vulkan).
  - Built-in games run in **separate processes** `:game1`…`:game5`
    (`AndroidManifest.xml:284-316`), managed by `SlotRegistry` and `SlotHostService`.
  - A slot process talks to the launcher process through a `Messenger` protocol
    (`K/libretro/slot/SlotProtocol.kt`: start session, resumed, paused, save written, cache for
    quit, end session, and so on).
  - This isolates crashes and gives each core a clean process; cores cannot be unloaded safely
    in-process. It also allows several suspended games at once ("keep games alive"), weighted
    per platform.
- **JNI surface** (`libretrodroid/src/main/java/com/swordfish/libretrodroid/LibretroDroid.java`,
  82 natives):
  - load from path, bytes or virtual files (VFS)
  - step, pause, resume
  - serialize and unserialize state, serialize and unserialize SRAM, memory get and set
  - disk control, controller types, variables (core options), cheats
  - a rewind buffer
  - shader configuration, integer scaling, black-frame insertion, viewport and crop
  - **secondary output** (a second display), screen split
  - sensors, rumble, frame speed, audio latency
  - rcheevos achievements init
- **In-game menu** (`K/libretro/ui/InGameMenu.kt:71-88`): Resume, Quick Save/Load (with a quick
  history strip), Manage States (a split view of slots with screenshots), Swap Disc, Settings
  (shaders, frames, core options, controls), Cheats, Achievements, View Manual, Walkthrough
  panel, Netplay, Touch controls, Speedrun, Swap Screens, Reset and Quit.
- **Shaders and overlays**
  - GLSL catalog shaders are downloaded from the libretro glsl-shaders repo. Multi-pass `.glslp`
    chains are parsed and custom shaders can be imported (`K/libretro/shader/`).
  - "Frames" are bezel overlays (`K/libretro/frame/`).
  - The video settings manager handles aspect, integer scaling and BFI.
- **States**
  - Slots 0–N plus an "auto" slot, each with a screenshot (`K/libretro/SaveStateManager.kt`).
  - Auto-restore mode is Restore, Prompt or Off.
  - The auto state is loaded only if the SRAM inside it matches the save on disk. On a
    mismatch the state is skipped: the disk save is written into the core, the core is reset
    and the game boots fresh from the save (`loadAutoSlotMatchingSave`,
    `K/libretro/SaveStateManager.kt:722-751`). **The battery save wins over a stale resume
    state**, so a save synced from another device is never silently undone by an old auto
    state.
- **Interaction with sync**
  - The built-in engine reports SRAM writes through the slot link. The launcher process caches
    the save and runs the session end exactly as for an external emulator.
  - On a snapshot server the auto state travels with the snapshot.
  - Hardcore mode forbids states, cheats and rewind (`ra-compliance` skill, CONTRIBUTING law 6),
    and hardcore saves carry their marker.

## 4. External emulator launching

- **Emulator database**: `K/data/emulator/EmulatorRegistry.kt` (2,199 lines) has about 80
  `EmulatorDef`s plus families matched by package pattern (Dolphin forks, Vita3K forks, ...).
  Each def holds:
  - package, display name, supported platforms
  - a launch action and a `LaunchConfig` subtype:
    - `FileUri`: ACTION_VIEW with a FileProvider URI
    - `FilePathExtra`: the absolute path in `ROM`, `rom` or `romPath`
    - `RetroArch`: explicit activity with extras `ROM`, `LIBRETRO` (core `.so` path),
      `CONFIGFILE`, `IME`, `DATADIR`, `SDCARD` and `EXTERNAL`
      (`K/data/emulator/GameLauncher.kt:1285-1320`)
    - `Custom`: activity class plus typed extras, for example Dolphin's `AutoStartFile`
  - intent flags, the default launch method (INTENT, or SHELL via `am start` for emulators
    that hold all-files access, `GameLauncher.kt:1610-1640`), a download URL or GitHub release
    source for in-app emulator install and update, and `requiresEmulatorKill` (Vita3K).
- **User customisation**: per-emulator and per-platform launch args (data/extras/clipData
  binding, flags), a choice of core for RetroArch and built-in, and ad-hoc apps for unknown
  emulators (no save sync).
- `EmulatorDetector` scans installed packages (QUERY_ALL_PACKAGES).
  `EmulatorConfigRegistry` / `*ConfigSpec.kt` can even **write emulator config files** (Eden,
  DuckStation, ARMSX2, Dolphin, Cemu, Vita3K), with values checked against pinned upstream
  commits (`.claude/skills/platform-support/SKILL.md`).
- **Detecting session end** (critical for save upload):
  1. **Launcher regains focus.** When the launcher window gains focus,
     `DualScreenManager.onLauncherWindowFocused` (`K/DualScreenManager.kt:2133-2157`) checks
     that the emulator really left the screen (`emulatorLeftScreen`). That rules out a launch
     still in progress or a game on the other display. It then calls
     `endSessionAfterEmulatorLeft` → `SessionEndCoordinator.endClosedSession()`.
  2. **Presence watch** (Android 10+ with Usage Access granted): every 2 s the service reads
     `UsageStats` events over a 2-minute lookback. `EmulatorPresenceDecision` decides whether
     the emulator activity is still foreground, accounting for the keyguard and a wake grace.
     Three consecutive misses end the session even if the launcher is not in front
     (`GameSessionService.kt:271-312`, :835-838).
  3. Sessions **shorter than 30 s with no save write seen** are cancelled without a save
     backup, though states are still kept (`SessionEndCoordinator.kt:32, :116-125`).
  4. Optionally the emulator is force-stopped after the session (user setting, or required by
     the emulator).
  5. If access to the save folder is denied, a blocking overlay offers "grant permission /
     disable sync / skip".

## 5. UI and UX

### 5.1 Navigation model

- Single activity `ArgosyActivity`, registered as LAUNCHER, HOME-capable and
  LEANBACK_LAUNCHER, using Navigation-Compose (`K/ui/navigation/NavGraph.kt`, `Screen.kt`).
- Main destinations: Home, Library (with platform, source and filter args), Collections,
  Collection detail, Virtual browser (genres and the like), Game detail, Save timeline,
  Downloads, Save Sync, Sync Monitor, Apps, Running (suspended games), Search, Manage Pins,
  Settings, Media, Music, Social and more.
- A **nav ring** (`K/ui/navigation/NavRing.kt`) is a user-ordered subset of pages shown in a
  floating nav bar and a drawer. **L1/R1 page** between them, with Home and Settings pinned.
- **Quick Menu on L3**: search, random, most played, top unplayed, recent, favourites.
  **Quick Settings on R3**: a right-side panel with theme, haptics, sounds, BGM, and on
  supported devices performance mode and fan.
- Game detail opens **from the focused tile**, scaling out of the tile's on-screen position and
  back into it on return (`K/ui/navigation/NavTransitions.kt`).

### 5.2 Home

`K/ui/screens/home/`, `K/domain/model/HomeLayout.kt`. Four selectable layouts:
- **Carousel** (default):
  - Vertical "rows" (`HomeRow`): Continue Playing, Favourites, Recommendations, one per
    platform, pinned collections, Android apps, Steam, and media rows.
  - Each row is a horizontal rail of covers. The focused cover is large and its neighbours sit
    at a "resting scale", 0.5 by default. Focus sits at the leading edge or the centre, and
    the alignment is configurable.
  - The background shows the focused game's art or fanart (blurred and tinted), with an
    optional YouTube video preview and a game logo and title section.
  - Up and down change row; left and right move within a row; A activates.
- **Auto grid**: a vertical or horizontal grid with lane counts.
- **Custom grid**: user-placed tiles, folders and pages like a phone launcher, with an option
  to auto-add new downloads.
- **Columns**: themed columns.
- Download progress is shown on tiles. There is an app bar (dock) at the top.

### 5.3 Library, game detail, saves UI

- **Library**: a platform list plus a game grid or list with filter chips (genre, players,
  franchise, region), one entry per sibling group, and a variant picker when downloading.
- **Game detail** (`K/ui/screens/gamedetail/`): collapsing header, metadata chips,
  screenshots, achievements, manuals with a reader, reviews, a save status row and a game menu
  opened by holding A.
- **Save management**:
  - Save Sync screen: a list of games with save status and per-device counts.
  - Save timeline: snapshot lanes with fork edges.
  - Per-game save channel management.
  - Restore from history pins the version.
  - Sync Monitor: a live view of sync activity.

### 5.4 Design system (`design-system-docs/`, `design-handoff/`)

- `design-system-docs/00–06` is a generic Android TV and Compose reference (focus, input,
  navigation, theming, TV components, launcher manifest). It is useful background, not
  Argosy-specific decisions.
- **`design-handoff/CONTROL-FOUNDATIONS.md`** holds the real decision record. Key rules:
  - "Modern, clean, real game console. Not Material." Chrome is neutral and near-black, with an
    elevation ramp (`#050507 → #13141a → #1c1e26 → #262834`). **Colour comes from accents and
    per-game art**: the focus halo, CTA shadow, wallpaper bloom and progress fill are tinted
    from the cover palette.
  - Radius roles: panels 6 dp, controls 8 dp, pills only for value chips.
  - Density: container metrics are about 30% tighter than Material (40 dp menu rows, 44 dp
    buttons); the type scale is unchanged.
  - **Focus treatment per component class** (lift, halo, fill, stripe, ring). Hard rule:
    **focus never moves or scales controls**. The one exception is the cover tile's lift.
  - Control silhouettes are distinct: nav row with chevron, checkbox, boxy toggle, an enum
    with **filled triangles** (L/R cycles, A opens a list), a stepper `- value +`, and a flush
    slider. **A always means enter, commit or toggle, never adjust.**
  - Centered-cursor scrolling lists that clamp at the ends, including non-focusable headers.
  - "**The control is the guide**": the footer hint bar is a singleton that appears only for
    non-obvious bindings, collapses smoothly and follows positional ordering.
  - Confirm modals: symmetric neutral buttons, the safe action focused by default, and
    destructiveness shown in red without using red for focus.
  - Sortable lists: X lifts, the d-pad moves, A drops, B cancels.
- **`design-handoff/THEMING.md`**:
  - No layout-engine theming in the ES-DE style; themes are "packs" of colours, sounds,
    backdrops and fonts.
  - Surface tint is a single knob with a value lift.
  - Procedural **backdrop patterns**: a grid lattice with cell, vertex and edge layers, a seed,
    and drift or sway motion gated by a reduced-motion tier.
  - User TTF/OTF fonts and sound packs. Their prerequisite is a polyphonic SoundPool rework,
    because fast d-pad sound replay is currently broken.
- **Tokens**: `design-system-docs/tokens.json` (with a schema) defines colour schemes and
  semantic and domain colours, accent presets, spacing, radius, layout, the type scale,
  **motion** (focus springs with damping 0.6 and stiffness 400, plus a reduced variant;
  tween durations 100–4,700 ms), input debounce, and per-component tokens. It is generated
  into Kotlin by `scripts/gen-tokens.mjs` into `K/ui/theme/generated/`. Literal `.dp` or colour
  values in UI code fail CI.
- **Focus implementation**:
  - Compose focus is **not** used for navigation.
  - Each screen has an `InputHandler` and its ViewModel owns the selection index.
  - `InputDispatcher` keeps a modal stack, a view handler per route and a drawer handler,
    plays sound and haptic feedback per result, and applies a wrap mode (off, wrap, or hard
    stop on key repeat) (`K/ui/input/InputDispatcher.kt`).
  - Each window has one root focusable "key sink", otherwise Android throws an ANR because the
    window has no focused view.
  - Touch uses `clickableNoFocus`.
  - Every feature must work with both touch and gamepad (AGENTS.md "Feature completeness").

## 6. Input

- **Key mapping** (`K/ui/input/GamepadInputHandler.kt:531-580`): Android keycodes map to
  semantic events:
  - Confirm, Back, ContextMenu, SecondaryAction
  - Prev/NextSection (L1/R1), Prev/NextTrigger (L2/R2)
  - Menu (Start), Select, L3 and R3 clicks, Home (Mode)
  - **Swap A/B, X/Y and Start/Select per controller profile**
- Analog sticks emit d-pad events with repeat. The right stick has its own events.
- Long-press Confirm and Select are supported, along with input dedup and debounce.
- **Controller profiles** (`K/core/input/ControllerProfiles.kt`) are saved per pad, keyed by
  `vendor:product:...`, with a fallback by model and a layout token (auto, nintendo or xbox) to
  label button glyphs. The active pad is tracked so on-screen glyphs match the controller.
- **In-game (built-in)**:
  - Per-platform RetroPad mappings (`K/data/repository/InputPresets.kt`) and controller seat
    assignment for multiple pads (`K/hardware/pad/PadSeats.kt`).
  - Hotkeys scoped globally, per platform or per core: quick save and load, fast forward,
    rewind, menu, suspend, reset, cycle core option, speedrun splits, and more
    (`K/data/local/entity/HotkeyEntity.kt:7-29`).
  - Touch overlay layouts per core (`K/libretro/touch/`).
- Handheld specifics: Home/Mode key handling, a back-hold gate, system hotkey detection, and
  per-vendor LED, fan and performance controllers (Odin, AYN, Ayaneo).

## 7. Weak, unfinished or risky areas (and what a new project can do better)

1. **The save-sync complexity spiral.**
   - Three server protocols coexist (legacy timestamps, negotiate, snapshots), plus
     Secure-Saves on and off, plus per-emulator handlers, plus Sigil versus legacy archive
     formats, plus multi-account.
   - The maintainers' audit (`docs/save-sync-flow.md`) documents many defects. AGENTS.md calls
     the area "incredibly complex" and requires live-server proof for any change.
   - **Do better:** target one server protocol (the snapshot/channel API, or negotiate if you
     must support released servers), and design the single pipeline the audit describes from
     day one: one lock, locator, hasher, writer, ledger and pure decision function.
2. **Client timestamps were used for decisions.**
   - The legacy `ConflictDetector`, mtime fallbacks in the inventory, and "newer timestamp
     wins" on first contact with negotiate on 5.3.1 all relied on clocks.
   - **Do better:** hashes plus a stored "last transfer" anchor (a three-way merge base), with
     server-side compare-and-swap.
3. **Hash drift between client and server.**
   - The client re-implements RomM's zip hash, and there is a warning log for when they
     differ.
   - The hardcore trailer changes the bytes.
   - PS2 and GameCube hashing was inconsistent.
   - **Do better:** share the identity code with the server (Sigil), or let the server compute
     and return the canonical hash and store the server's hash as the authority.
4. **Session-end detection is heuristic.**
   - It relies on focus returning, polling UsageStats (which needs a special permission), and
     dropping short sessions under 30 s with no save write.
   - Live caching during play is the safety net, but it also means torn multi-file units, which
     the audit acknowledges.
   - On Windows a new frontend can track the child process; on Android the same problem
     remains.
5. **Library sync uses a gallery endpoint as a mirror feed.**
   - The payload is heavy: 45% is RA metadata, and `with_files` triggers a server N+1.
   - Offset paging, inferred deletions, and an `updated_after` that misses file-only changes.
   - **Do better:** lobby RomM for (or contribute) a sync projection with a cursor and
     tombstones, as proposed in `docs/romm-sync-optimization.md`.
6. **Tokens are stored in plain text**, and there is no refresh or expiry handling, even though
   device-auth returns `expires_at`. Use the OS keystore (Windows Credential Manager, Android
   Keystore).
7. **Favourites merge as a union**, so a removal made on another device is resurrected by a
   full merge (`RomMCollectionSyncService.kt:93-129`). Track removals as tombstones.
8. **Shared save folders**: serial-keyed emulators (Switch, PSP hacks, GameCube hacks) share one
   folder across regional copies and hacks locally, so one copy's save can be uploaded under
   another's rom id ("Known limitation", `save-id-to-path.md`).
9. **Untested paths**: the docs say some save layouts were "read out of each emulator's source,
   not observed on device" (PS3, Xbox 360). Version-shape drift caught the team out at least
   once (`category: null` vs `"game"`, issue #173).
10. **Scale and build health**: about 474k lines; Compose compile times needed a stability
    config to go from more than 42 min to about 12; god classes such as `LibretroActivity`
    (4,622 lines), `DualScreenManager` (more than 2,000), `DownloadManager` (2,466) and
    `GameLauncher` (2,181). Feature sprawl (social,
    BLE, media server clients, netplay, Steam) dilutes the core.
11. **Open UI items** from the design handoff:
    - Material AlertDialogs still need migrating.
    - `FooterHint.hidePriority` hides the wrong hints first.
    - Centered-cursor lists are missing end clamping.
    - The sound manager cannot replay sounds quickly during fast navigation.
    - Three Android Dialog windows sit outside the input system.
12. **Variant files** (translations, patches) skip save sync entirely, because RomM saves have
    no per-file target. Snapshot channels are keyed by `rom_file_id`, which may fix this.
13. **Emulator settings, core options, input mappings and launcher settings are not synced**
    across devices. RomM has no home for them today; a new project could store a small "device
    profile / settings" blob (and decide whether it belongs on RomM).

## 8. Design decisions this suggests for a new Rust frontend

1. **Which RomM save API and minimum server version.**
   - Snapshots and channels (RomM master; feature-detected through heartbeat `SAVE_SYNC`) give
     compare-and-swap, parents, branches, hardcore flags and state banks: the cleanest model.
   - Negotiate (≥ 4.9) works on released servers but decides by timestamps on first contact.
   - Supporting all three, as Argosy does, multiplies complexity.
2. **Source of truth.** Argosy makes a local versioned cache the authority ("Secure Saves").
   The disk is reconciled against it before every launch, and the server is reconciled through
   a ledger. You need to decide whether to adopt that, or treat the emulator's files as the
   truth (Argosy's permissive mode), or offer both.
3. **Save identity and hashing.** Options:
   - bind Sigil (a C library the RomM server also uses);
   - re-implement its rules;
   - limit yourself to simple `.srm`-style single files at first.

   Also decide the canonical hash (server-reported versus client-computed) and an identity
   hash that ignores RTC and clock companions.
4. **Slot and channel model.**
   - One "autosave" head per game plus optional named slots and branches?
   - Is hardcore its own key?
   - How is "the user restored an old version" (a pin) represented and cleared?
5. **Conflict UX.** Mine, Theirs, Branch or Revert; safe defaults; always back up bytes before
   overwriting; persist conflicts across restarts; an inbox of unresolved conflicts.
6. **States, screenshots, play time and settings.**
   - Which of them sync? (Argosy syncs states and play sessions, not settings.)
   - How do you stop an auto-resume state from contradicting a newer synced save?
7. **Session-end detection per OS.**
   - Windows: child process exit or a job object.
   - Android: no reliable signal, so focus-return plus UsageStats plus live file watching, as
     in Argosy.
   - Whether to cache saves live during play, and whether short sessions are thrown away.
8. **Embedded libretro versus external emulators**, and on what schedule.
   - Embedding gives you exact save and state paths and hooks.
   - External emulators need a big path registry and `retroarch.cfg` parsing, and still leave
     unsolved edge cases (shared serial-keyed folders, Android/data access).
9. **Library mirroring.**
   - A full local mirror (SQLite) with a cursor and delta sync?
   - How to prove deletions: Argosy combines identifiers with permissions.
   - Whether to push RomM upstream for a sync-friendly endpoint.
   - One local row per server rom, with grouping only as a display concern.
10. **Auth and multi-account.**
    - Device-code pairing (RFC 8628, RomM 5.0+) as the main path, with a pairing code or
      pasted token as fallbacks.
    - Store tokens in the OS keystore.
    - Support several accounts per device, and LAN/WAN addresses?
11. **Platform and emulator mapping.** Build one resolver used by both launch and sync (Argosy's
    hard-won rule). Key the save layout by (emulator, platform), never by emulator alone.
12. **Input and focus model and the design system.**
    - Index-driven focus owned by the app rather than the toolkit, with one input dispatcher
      and per-screen handlers.
    - Tokens in JSON with code generation.
    - A neutral chrome with per-game art tint.
    - "The control is the guide" footers.
13. **Scope.** What to exclude: media servers, social, netplay, Steam and the like. Argosy's
    sprawl is a cautionary tale.

---

### Appendix A: key file index

| Area | Files (`K/` = `app/src/main/kotlin/com/nendo/argosy/`) |
|---|---|
| API | `K/data/remote/romm/RomMApi.kt`, `RomMModels.kt`, `RomMSaveModels.kt`, `RomMSyncModels.kt`, `RomMSnapshotModels.kt`, `RomMDeviceModels.kt`, `RomMPlaySessionModels.kt` |
| Auth and connection | `RomMConnectionManager.kt`, `RomMApiFactory.kt`, `DeviceAuthPoller.kt`, `RomMCapabilities.kt`, `RomMReachability.kt`, `K/ui/screens/setup/RommSignInDelegate.kt`, `K/data/local/entity/RomMAccountEntity.kt` |
| Library | `RomMLibrarySyncService.kt`, `RomMCollectionSyncService.kt`, `RomMSyncFilter.kt`, `RomMVisibilityService.kt`, `K/domain/usecase/sync/SyncLibraryUseCase.kt`, `K/data/cache/ImageCacheManager.kt` |
| Downloads | `K/domain/usecase/download/DownloadGameUseCase.kt`, `K/data/download/DownloadManager.kt`, `RomStagingManager.kt`, `transfer/`, `ZipExtractor.kt`, `K/data/emulator/M3uManager.kt` |
| Save sync (facade) | `K/data/repository/SaveSyncRepository.kt`, `SaveSyncApiClient.kt`, `SaveUploader.kt`, `SaveDownloader.kt`, `SaveCacheManager.kt`, `SaveSyncOrchestrator.kt`, `ActiveSaveDiskJudge.kt`, `ConflictDetector.kt` |
| Save sync (engines) | `K/data/sync/SyncCoordinator.kt`, `NegotiateInventory.kt`, `strategy/*`, `snapshot/*`, `CrossEmulatorSaveMigrator.kt`, `SaveSyncWorker.kt`, `ReconcileEffectApplier.kt` |
| Save paths | `K/data/emulator/SavePathRegistry.kt`, `StatePathRegistry.kt`, `RetroArchConfigParser.kt`, `K/data/sync/SavePathResolver.kt`, `K/data/sync/platform/*` (incl. `SigilSaveHandler.kt`), `K/data/sync/SaveArchiver.kt` |
| Sessions | `K/data/emulator/PlaySessionTracker.kt`, `GameSessionService.kt`, `K/ui/screens/common/SessionEndCoordinator.kt`, `K/domain/usecase/game/LaunchWithSyncUseCase.kt` |
| Launching | `K/data/emulator/EmulatorRegistry.kt`, `EmulatorResolver.kt`, `GameLauncher.kt`, `EmulatorDetector.kt` |
| Built-in emulation | `K/libretro/LibretroActivity.kt`, `SaveStateManager.kt`, `LibretroCoreManager.kt`, `slot/*`, `ui/InGameMenu.kt`, `shader/*`; `libretrodroid/` |
| UI and input | `K/ui/navigation/*`, `K/ui/screens/home/*`, `K/domain/model/HomeLayout.kt`, `K/ui/input/*`, `K/core/input/ControllerProfiles.kt`, `design-handoff/*.md`, `design-system-docs/tokens.json` |
| Docs | `docs/save-sync-flow.md` (must read), `docs/save-id-to-path.md`, `docs/romm-sync-rules.md`, `docs/romm-sync-optimization.md`, `testbed/romm/README.md`, `AGENTS.md` |
