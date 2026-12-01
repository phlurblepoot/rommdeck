# 2. RomM and the library

RommDeck's library *is* the RomM catalog, mirrored into a local SQLite database so it can be browsed instantly and offline. A game file on the device is an **install** of a RomM game. RommDeck has no separate local library.

Reference: `docs/research/romm-api.md` (the RomM server API as of 5.4.1 and 5.5.0-beta.1).

## 2.1 Servers and accounts

- **v1: one server and one user per install** (proposal P1). The schema keys everything by `server_id` anyway, so several servers or accounts can come later without a migration.
- A server record holds:
  - its addresses (for example LAN and public), the RomM version and capabilities;
  - the `device_id` the server assigned to this device;
  - the user id and username;
  - the per-entity sync watermarks.
- Signing out keeps installed games and the save vault. It clears the token and stops sync.

## 2.2 Talking to RomM

### Supported versions

- **Minimum: RomM 5.4.0.** That is the first release with everything v1 needs: device pairing, `updated_after`, `/identifiers`, negotiate-based save sync and play sessions. The owner runs 5.4.
- **5.5 (beta at the time of writing)** adds channels and snapshots. RommDeck switches to them automatically (see [03](03-save-sync.md)).
- An older server gets a clear "RomM 5.4 or newer is required" message.

### Capability detection

`GET /api/heartbeat` is public. RommDeck calls it at start-up and when reconnecting, and records:

| Heartbeat field | Used for |
|---|---|
| `SYSTEM.VERSION` | Version gates and diagnostics |
| `SAVE_SYNC` (present only on 5.5+) | Turns on the channel/snapshot sync path |
| `FILESYSTEM.TITLE_ID_EXTRACTION_ENABLED` | The server has sigil: save-format conversion is available |
| `DEVICE_INSTALL.ENABLED` | "Send to device" from the RomM web UI (later milestone) |
| `METADATA_SOURCES.RA_API_ENABLED` | RetroAchievements data is available |
| `OIDC.*`, `FRONTEND.DISABLE_USERPASS_LOGIN` | Which sign-in fallbacks to offer |

### The API client (`rd-romm`)

- A hand-written client with typed requests and hand-written `serde` DTOs covering only the fields RommDeck stores.
  - Fixture tests replay about 40 real responses recorded from each supported version (5.4.1 and 5.5.x).
  - The docs and the code disagree in places, so the server code wins.
- Deserialisation is tolerant: unknown fields are ignored and missing optional fields default.
- Every DTO has fixture tests recorded from both server versions.

### Known quirks the client handles

These were collected from the RomM source and from what NeoStation and Argosy learned the hard way.

| Quirk | Handling |
|---|---|
| A hidden ROM, platform or firmware answers 404, exactly as if it were missing | Treat 404 on a known item as "no longer visible". Never as an error that blocks other work. |
| Some timestamps arrive without a time zone (NeoStation saw this) | Parse with an offset; treat a zone-less value as UTC |
| Offset paging shifts while the library changes | Snapshot the ID list (`with_rom_id_index=true`), then hydrate by `rom_ids=` in batches of 500 |
| Changes to per-user data (rating, status, last played) do **not** bump the ROM's `updated_at` | Refresh per-user data separately (§2.4) |
| A rescan bumps `updated_at` on many ROMs | Expect large deltas. Re-download artwork only when its path or `?ts=` changes. |
| `/platforms` returns platforms with no games | Hide platforms where `rom_count == 0` |
| `download_path` values are not URL-encoded (a `#` in a name breaks naive parsing) | Build URLs with a proper encoder from path segments |
| `ss_metadata.*_path` values are relative to `/assets/romm/resources/` | Prefix them; a bare path returns the web app's HTML with status 200 |
| OAuth refresh tokens are single use and rotate | Prefer the long-lived device token. If the password grant is used, serialise refreshes behind one lock. |
| Every path works with and without a trailing slash | Always use no trailing slash |

## 2.3 Pairing and authentication

The primary sign-in is RomM's **device authorization flow** (RFC 8628 style). You approve the device from a phone or computer that is already signed in to RomM, so you never type a password with a controller. It also works on servers that only allow OIDC login, and it registers the device in RomM in the same step.

```mermaid
sequenceDiagram
  participant U as User
  participant D as RommDeck
  participant S as RomM server
  participant P as Phone / browser
  U->>D: Enter server address
  D->>S: GET /api/heartbeat
  S-->>D: version, capabilities
  D->>S: POST /api/auth/device/init (device id, name, client, scopes)
  S-->>D: device_code, user_code, verification path, interval
  D->>U: QR code for <server>/pair/device?user_code=XXXX, plus the code in large type
  U->>P: Scan QR, sign in, approve
  P->>S: approve(user_code, scopes)
  loop every `interval` seconds until approved, denied or expired
    D->>S: POST /api/auth/device/token (device_code)
  end
  S-->>D: rmm_… token, device_id, scopes
  D->>D: Store token in the OS keystore
  D->>S: GET /api/users/me
```

Details:
- `client_device_identifier` is a random UUID generated once per install and stored. RomM de-duplicates devices on it, so pairing again does not create a duplicate device.
- The device name defaults to the hardware model (for example "AYN Thor" or "DESKTOP-ABC (Windows)") and can be edited (Settings → Server → Rename this device). The new name is kept on this device and sent to RomM with `PUT /api/devices/{id}` `{name}` (verified on 5.4.1; a device-bound token may rename its own device). When RomM cannot be told (offline, or it refuses), the name stays here and RomM gets it the next time this device pairs, since pairing sends the device's name.
- **Requested scopes:**
  - `me.read`, `me.write`;
  - `roms.read`, `roms.user.read`, `roms.user.write`;
  - `platforms.read`, `firmware.read`;
  - `assets.read`, `assets.write`;
  - `devices.read`, `devices.write`;
  - `collections.read`, `collections.write`.

  `me.write` covers settings sync; whether it is enough for writing `ui_settings` must be verified on 5.4.
- **Polling:** RommDeck honours `interval` and `slow_down`. The code expires after 10 minutes; RommDeck then offers a new code.
- **Cancel** (`pair_cancel`): the user backs out of the code screen. The core forgets the pairing at once; it never holds its lock while a poll's request is on the network, so the cancel does not wait. A poll answered after the cancel (even an approval) is dropped and reported as `Cancelled`, and the next poll finds no pairing. The server's code simply expires.
- **Fallbacks**, in this order:
  1. Paste a client API token created in RomM's web UI.
  2. Enter an 8-character pairing code generated for an existing token (`/api/client-tokens/exchange`).
  3. Username and password through the OAuth password grant, only when the server allows it.

  Fallbacks 1 and 2 give tokens that are not bound to a device, so RommDeck registers the device itself with `POST /api/devices` and passes `device_id` explicitly to sync endpoints.
- **Losing access.** A 401 means the token was revoked or expired. RommDeck shows "Reconnect to RomM", which runs pairing again. Nothing local is lost.

## 2.4 The local catalog mirror

### Tables (simplified)

| Table | Holds |
|---|---|
| `platform` | id, slug, fs_slug, name, display name, `rom_count`, category, generation, logo, `updated_at` |
| `game` | id, platform, names (display, sort, alternatives), summary, release date, genres, franchises, companies, regions, languages, tags, media references (cover small/large, screenshots, video, manual), provider ids (IGDB, SS, RA, …), `ra_id`, `title_id`, `save_target`, multi-file flags, total size, sibling group, `updated_at`, `removed_at` |
| `game_file` | file id, game, file name and relative path, size, CRC/MD5/SHA-1, category (game, dlc, update, manual, …), top-level flag |
| `game_user` | per-user data: rating, difficulty, completion, status, backlogged, now playing, hidden, last played, `updated_at` |
| `collection`, `collection_game` | regular and smart collections (favorites is a regular collection flagged `is_favorite`), membership, `updated_at`, `removed_at` |
| `game_detail_cache` | the full `GET /roms/{id}` response for the game page, with `fetched_at` |
| `game_fts` | an FTS5 index over names, file name, developer, publisher, genres and platform |
| `sync_watermark` | per entity type: the newest server `updated_at` seen |

### First sync after pairing

1. `GET /platforms`. Store every platform; the UI hides empty ones.
2. For each platform, smallest first, so the UI fills in quickly:
   1. `GET /roms?platform_ids=<id>&with_rom_id_index=true&limit=1&with_char_index=false` to get the ordered ID list.
   2. Hydrate in batches of 500 with `GET /roms?rom_ids=…&with_files=true&with_provider_metadata=false`.

      **RomM 5.4.1 ignores both `rom_ids` and `with_provider_metadata`**; they work from 5.5.0-beta.1. On 5.4 the client pages through the platform by id instead, and fetches any missing ids one at a time.

   The UI can browse each platform as soon as it arrives. A progress card on Home shows the overall count.
3. `GET /collections`, then `GET /collections/smart`. If no favorites collection exists, RommDeck creates one the first time the user favourites a game.
4. Record watermarks as the maximum server `updated_at` received per entity type. They are server time, never the device clock.

   Watermarks are recorded only once the whole first sync has finished, so an interrupted first sync starts over; a refresh asked for before then runs the full sync.

Argosy measured about 383 MiB of JSON for 24,000 ROMs, with 45% of it RetroAchievements data. RommDeck keeps list payloads small (no provider metadata, no RA data) and fetches the heavy detail for one game only when its page opens.

### Delta refresh

1. Heartbeat. If the version changed, re-detect capabilities.
2. `updated_after = watermark − 1 hour` on platforms, ROMs and regular and smart collections. The one-hour overlap tolerates clock skew between server processes. ROM deltas use the same ID-list-then-hydrate pattern as the first sync.
3. **Removals.** Diff the cheap `/identifiers` lists (ROMs, platforms, collections) against the mirror. A missing item is marked `removed_at`, not deleted. Safety rules (Argosy's lesson):
   - If any identifiers call fails, apply no removals this round.
   - If more than 20% of the library would disappear at once, ask the user before applying. The refresh reports how many were held back; once the user agrees, the identifiers are fetched again and only what is still missing is removed.
   - Never delete installed files automatically. A removed game that is installed shows as "No longer on the server", with a button to delete the files.
   - A platform is marked removed only once none of its games is left.
   - **Self-healing:** anything the identifiers list but the mirror lacks, or has marked removed, is fetched by id. A removal applied in error, or a game whose `updated_at` is older than the watermark, comes back on the next refresh.
4. **Per-user data.** RomM does not bump `updated_at` when it changes, so it gets its own passes:
   - On every refresh, fetch the 200 most recently played (`order_by=last_played&order_dir=desc`).
   - Re-hydrate `game_user` for installed and favourite games.
   - Once a day, hydrate it for the whole library in the background.
5. **Firmware:** once a day, `GET /firmware`. It has no `updated_after`, but the list is small. It is stored in its own `firmware` table; when the daily jobs last ran is kept in `library_job` (device time, unlike watermarks).

The lists do not show games the server reports `missing_from_fs`, or games the user hid in RomM (`hidden`). Installed games the server removed stay listed as "No longer on the server". A platform is listed while it has games to show, counted in the mirror rather than from `rom_count`, so platforms appear as their games arrive.

### When refreshes run

- At start-up, if the last refresh was more than 5 minutes ago.
- When returning from a game.
- Every 15 minutes while RommDeck is in the foreground.
- On manual refresh.
- Right after pairing.

There is no catalog refresh while RommDeck is closed. Save sync has its own background schedule (see [03](03-save-sync.md)).

Later option: RomM pushes a `scan:done` event over Socket.IO, but only to clients with a browser session cookie. If a token-authenticated push channel appears in RomM, RommDeck will use it to refresh right after a server scan.

## 2.5 Installs and library folders

- **Library roots.** The user picks one or more folders (internal storage, SD card, external drive). Games are stored as:
  - `<root>/<platform fs_slug>/<file>` for single-file games;
  - `<root>/<platform fs_slug>/<game fs_name_no_ext>/…` for multi-file games, keeping the server's relative paths.

  Defaults:
  - Windows: `%USERPROFILE%\RommDeck\Library`.
  - Android: `/storage/emulated/0/RommDeck/Library` (the sideload build has all-files access, see [08](08-platforms.md#android)).
    The core chooses this itself on Android. A folder other apps cannot read (an app's private storage, or anything under `Android/data` or `Android/obb`) is never used for installs, because emulators could not open the games: RetroArch starts with a black screen. A game an earlier build installed in such a folder does not launch; RommDeck asks the user to download it again.
  - macOS: `~/RommDeck/Library`.
- **Install record:** game, root, relative path, the list of files (file id, path, size, SHA-1, verified flag), installed date, size, and last played on this device.
  - Paths are relative to the root (absolute for linked installs).
  - A single-file game downloaded with extra files (DLC, updates) uses the multi-file folder layout.
  - Names from the server are sanitised, so `..`, absolute paths and, on Windows, reserved characters cannot leave the root.
- **Install states:**

```mermaid
stateDiagram-v2
  [*] --> NotInstalled
  NotInstalled --> Queued: download
  Queued --> Downloading
  Downloading --> Paused: pause / offline
  Paused --> Downloading: resume
  Downloading --> Verifying
  Verifying --> Extracting: player needs extracted files
  Verifying --> Installed
  Extracting --> Installed
  Downloading --> Failed
  Verifying --> Failed
  Failed --> Queued: retry
  Installed --> Missing: files gone from disk
  Missing --> Queued: re-download
  Installed --> Orphaned: game removed from server
  Installed --> NotInstalled: uninstall
```

- **The library-folder picker** (onboarding step 4, and Settings → Library folders; `rd_core::onboarding`). It proposes the OS default above (or the folder already in use) and checks any folder; the first problem wins: an empty path; a folder emulators cannot read (Android app-private storage, `Android/data`, `Android/obb`); Android shared storage without all-files access; something that is not a folder; a folder RommDeck cannot write to (a probe file is created and removed in the folder, or in the nearest existing folder above it). It shows the free space and flags under 4 GiB. Desktop picks folders with the OS dialog; Android, which has no folder picker, takes a typed path (an SD card, say). Using a folder creates it, adds it to the library folders and makes it **the folder new downloads go to** (setting `library_root_default`). Downloads use that folder while it exists and emulators can read it; otherwise the default folder when it is a library folder, else the first usable one, else the default folder is added.
- **Existing files.** Settings → Library → "Find games I already have" hashes a folder in the background (SHA-1/MD5/CRC, cached by path, size and mtime). It matches files against the hashes already in `game_file`, so most matches need no server call; `/roms/by-hash` is the fallback. A match becomes a *linked* install, and the file stays where it is. Files that match nothing are listed in a report and not shown in the library. Uploading them to RomM could come later.
- **Space management:** per-root usage, plus a "free up space" view of installs sorted by last played, with sizes (`rd_core::storage`). Each folder lists its games largest first. "Free up space" puts first the game untouched longest: the later of when it was last played (here or anywhere) and when it was installed, so a game installed yesterday is not suggested before one last played a year ago; ties go to the bigger game. Several games are uninstalled at once, and the report says what was freed.

## 2.6 Downloads

- **File by file** (proposal P3), from `GET /api/roms/{file_id}/files/content/{file_name}`. The server hands this to nginx, so HTTP Range works and every file can be resumed. Single-file games use the same path.
  - The alternative is the server's on-the-fly zip of a multi-file game, which is also resumable but must then be extracted. Per-file keeps the server's folder layout and lets the user skip parts.
- **Which files:** by default the files whose category is `game`, or that have no category. When a game also has DLC, updates or manuals, the download dialog lists them as options.
- **Mechanics:**
  1. Write a `.part` file on the same volume as the target.
  2. Resume with `Range` and `If-Range`.
  3. Check the size, then the SHA-1 (or MD5 or CRC when SHA-1 is missing).
     - **RomM hashes compressed files by their contents**, not the archive. For a zip it records the hash of the **largest member's decompressed bytes** (`roms_handler._calculate_rom_hashes`; verified against both server versions with a pinned test vector). RommDeck compares the same way when the whole-file hash does not match.
     - Other archives RomM hashes by content (7z, tar, gz, bz2, rar) are accepted on size alone until RommDeck can decompress them.
     - A file that still fails verification is fetched at most twice, then fails with a message suggesting a rescan in RomM.
  4. Rename atomically into place.
- **Multi-disc games:** RommDeck writes its own `.m3u` (discs in natural order) when the chosen player wants one (catalog flag `wants_m3u`). The server only generates one inside its zip.
  - The playlist is written for two or more discs. It lists the descriptors (`.cue`, `.gdi`, `.ccd`, `.mds`, `.toc`) when there are any, else the disc images.
  - It is recorded in the install (file id 0) and is what a player is handed to launch.
- **Archives:** when a downloaded file is a zip or 7z and the chosen player cannot open archives (catalog flag `accepts_archives: false`), RommDeck extracts it after verification. Whether to keep the archive is a setting.
  - Milestone 1 extracts zip only, into a folder named after the archive, where it replaces same-named files and keeps everything else. The archive is then deleted; the keep-archive setting comes later.
- **The queue:**
  - 2 downloads at a time.
  - "Play now" requests jump to the front.
  - Pause, resume, cancel and reorder. **Order** (`rd_download::order`): running downloads come first and are never interrupted; the waiting games (queued or paused) follow in one order, highest priority first, then the oldest, and a paused game keeps its place while the workers skip it; failed ones come last. Moving a waiting game renumbers the waiting games' priorities from n−1 (first) to 0 (last), so the order survives restarts, a game queued later (priority 0, newer) joins at the end, and "Play now" (the highest priority plus one) still jumps ahead.
  - Speed and time left: a moving average of the bytes per second between progress samples (time constant 3 s), reported with each progress event; no speed after 5 seconds without a byte.
  - Retries with backoff.
  - The queue survives restarts.
  - Before starting, check that free space covers the size, plus the extracted size when known, plus 10%. The check runs when the game is queued and again before each attempt, for the bytes still to come.
  - **Retry rules:** exponential back-off from 2 seconds, capped at 5 minutes. Five failed attempts mark the download Failed, except while offline: then the cap is a minute and it never gives up. A hash mismatch deletes that file's part and fetches it again. A file whose size on the server differs from the mirror fails at once with "refresh the library".
- **Download and play.** Pressing Play on a game that is not installed offers "Download and play". The download goes to the top of the queue, shows progress on the tile and in the status bar, and the game launches when it is installed.
- **Android:** downloads run under a foreground service with a progress notification. On Android 14+, user-initiated data-transfer jobs are used where available. Android 15 limits `dataSync` foreground services to 6 hours per day, so long queues may need to resume later.
- **Later:** RomM's "send to device" install queue (the `/devices` socket, which needs the device-bound token RommDeck already has), so you can queue downloads to a handheld from RomM's web UI.

## 2.7 Artwork and media

- **Sources:**
  - Covers come from `path_cover_small` (tiles) and `path_cover_large` (focus and hero), with `url_cover` as a fallback. nginx serves them under `/assets/romm/resources/…` with no auth, and the `?ts=` parameter changes when the cover does.
  - Screenshots, video and manuals come from the game detail.
  - Logos, fanart, marquees, 3D boxes and physical (disc or cartridge) scans come from the provider media paths when the server scraped them.
- **Hero art** (the big background picture) uses the first available of: fanart, screenshot, then the cover blurred.
- **Pipeline (`rd-media`):**
  1. Fetch.
  2. Decode on the blocking pool.
  3. Resize to the sizes the layouts use (for example 256 and 512 px wide tiles, and the screen width for heroes).
  4. Store in the content-addressed media cache, keyed by (URL, `ts`, size).
  5. Compute a dominant colour for instant placeholders and for tinting the UI.
- **Prefetch:**
  - Always: installed and recently played games.
  - While browsing: the visible page plus the next one.
  - Optional: "Make the whole library available offline" downloads every cover, after showing the size estimate.
- **Cache cap:** an LRU cache, 2 GB by default on desktop and 1 GB on Android, adjustable.
- **Format and colour:** thumbnails are lossless WebP (PNG when WebP cannot encode one). The dominant colour is the average of the heaviest of 512 colour buckets, each pixel weighing 1 + 2 × its saturation, so a colourful area beats a larger grey or white border.
- **LRU bookkeeping:** a file's modification time is its last use (refreshed at most hourly on read). Eviction also runs by itself whenever a twentieth of the cap has been written.
- **Extra artwork sources** (SteamGridDB, ScreenScraper, iiDB) come in a later milestone. They fill gaps such as logos and heroes per game. The user's choices are stored locally and synced with settings.

## 2.8 Search, filters and collections

- **Search is local:** FTS5 over the mirror, instant and offline. It covers titles, alternative names, file names, developer, publisher, genre and platform. Every typed word must match as a prefix, so `zel twi` finds "Zelda: Twilight Princess".
  - **Parsing** (`rd_library::search::SearchText`): text is folded (lower case, common Latin diacritics removed) and split on anything that is not a letter or digit, as the index's tokenizer does. `"…"` matches whole words next to each other; `-word` leaves out the games it matches in any indexed field. At most eight terms count; FTS syntax never reaches the index.
  - **Ranking** (`rd_library::search::rank`) says how well the *name* matched, best first: the whole name (a leading "The", "A" or "An" may be left out); the start of the name (whole words, the last one cut short: `super mar`); words of the name in order (`sup mar`, or "Paper Mario" for `mario`); in any order; one of RomM's alternative names; only the file name, a company, a genre or the platform. Within a tier the player's own games (installed, favourite or played) come first, then names with fewer extra words, then the natural name order. Platforms (name or slug) and collections are ranked by the same rules.
  - **Speed.** Ranking reads ids, names and three flags per candidate, keeps only the requested page in order (a partial sort), then reads full rows for that page. On a 30,000-game mirror in an unoptimised test build, a one-letter query that matches every game takes about 0.25 s and typical queries 1–20 ms (`search_is_instant_on_thirty_thousand_games`); optimised builds are several times faster.
- **Filters** match RomM's: platform, genre, region, language, status, favourites, installed, has saves, has achievements, and players.
- **Collections:**
  - Regular and smart collections appear as folders.
  - Favourites is the collection flagged `is_favorite`.
  - RomM's virtual collections (by genre, franchise, developer, …) are fetched when opened and cached.
- **Smart folders computed locally:** Continue playing, Recently added on the server, Installed, Not installed, Never played.

## 2.9 Offline behaviour

- The whole catalog stays browsable, with cached artwork.
- Installed games launch. Save sync is skipped at launch and catches up later (see [03](03-save-sync.md)).
- Favourites, ratings, status and collection edits are recorded as **intents** in a pending queue and sent when the server is reachable.
  - Only the newest unsent favourite change per game is kept.
  - A refresh lays the pending changes over the server's membership, so they stay visible.
  - A change the server refuses for good (403, 404) is dropped and undone locally. A 401 keeps it until the user reconnects.
  - Without a known favourites collection, a local stand-in holds favourites until RommDeck finds the server's or creates one named "Favourites".
- Downloads pause and resume on their own.
- The status bar shows an offline indicator, and the Sync center lists what is waiting.
