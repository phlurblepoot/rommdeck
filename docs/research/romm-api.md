# RomM server API: what a native, sync-heavy client can use

Research notes for a Rust emulation frontend (Windows and Android first) that treats a RomM server as its only library and syncs saves, states, screenshots, play time and collections across devices.

## 0. What was analysed

| Item | Value |
|---|---|
| Repository | `https://github.com/rommapp/romm`, shallow clone at `/home/user/rommapp/romm` |
| Commit analysed | `87c44c659e3bd3fa5d3974263d73e4adcb90ec8e` on `master`, committed 2026-11-30 ("chore(deps): update frontend dependencies (#5807)") |
| Newest tag | `5.5.0-beta.1` (2026-11-21). Earlier: `5.5.0-alpha.3` (11-19), `5.5.0-alpha.2` (11-15), `5.5.0-alpha.1` (11-11) |
| Newest stable | `5.4.1` (2026-10-22), `5.4.0` (2026-10-10) |
| Docs | `https://docs.romm.app/latest/` is the **5.4.0** docs (`/versions.json`). Nothing for 5.5 is published yet. |
| Stack | FastAPI 0.165 / Starlette 1.10 on Python 3.14, SQLAlchemy 2.1, Redis/Valkey + RQ, python-socketio, nginx in front (`uv.lock`, `.python-version`, `docker/nginx/templates/default.conf.template`) |

All file paths below are relative to the repository root. Line numbers refer to the analysed commit.

### What changed between 5.4.x (stable) and 5.5 (beta)

I diffed the route lists of tag `5.4.1` and `master` (AST extraction of every route decorator under `backend/endpoints/`):

- **New in 5.5 (first appeared in `5.5.0-alpha.2`, migration `backend/alembic/versions/0161_save_channels.py`):** `/api/channels*`, `/api/snapshots*` (the content-addressed save/state sync model with history and branches), `GET /api/saves/layouts`, `POST /api/saves/{id}/content` (sigil save conversion and memory-card merge), `GET /api/roms/filter-values`, and the WebDAV `COPY` verb. `DetailedRomSchema` gained `user_channels`, `channel_file_id` and `snapshot_save_ids`. Heartbeat gained `SAVE_SYNC`.
- **Already in 5.4.x:** client API tokens, short-code token pairing, the RFC 8628-style device authorization flow, devices, `/api/sync/negotiate` and sync sessions, play sessions, activity heartbeat, device installs plus the `/devices` socket, the RetroArch WebDAV endpoint, `updated_after` on platforms, ROMs and collections, and `/identifiers` endpoints.
- Between `5.5.0-beta.1` and `master`, the snapshot code changed only slightly: about 200 lines in total, mostly hashing and neutral-unit handling. The wire schema is effectively what beta.1 ships.

**Implication:** target the 5.4 API as the baseline. Turn on the snapshots/channels sync path when `GET /api/heartbeat` returns a `SAVE_SYNC` key (or the version is 5.5 or later).

---

## 1. Conventions

| Topic | Behaviour | Source |
|---|---|---|
| Base URL | `https://host/api/...`. The OpenAPI spec is at `/openapi.json`. Swagger is at `/api/docs` and ReDoc at `/api/redoc`. FastAPI `version` = RomM version. | `backend/main.py:121-128`, nginx template `location /openapi.json` |
| Trailing slash | Every path is registered both with and without the trailing slash, and the server does not redirect. | `backend/utils/router.py`, `docs/BACKEND_ARCHITECTURE.md` §5 |
| Pagination | `limit`/`offset` (`PageParams`): default 50, **max 10,000** ("temporarily high until every app paginates"). The response is a `LimitOffsetPage {items,total,limit,offset}`. Only a few list routes are paginated. Most lists (platforms, saves, states, collections, firmware, devices, notifications) return everything at once. | `backend/endpoints/responses/base.py:30-52` |
| Datetimes | ISO 8601, always with a UTC offset (`UTCDatetime`). Filter params expect timezone-aware ISO strings. | `backend/endpoints/responses/base.py:11-18` |
| Hidden equals missing | A ROM, platform or firmware hidden from the user (per-user hides, permission group, age limit) answers 404 everywhere, exactly as a missing one would. List endpoints filter in SQL. | `AGENTS.md`, `backend/endpoints/Endpoints.spec.md` |
| Errors | 401 means no or bad credential. 403 means a scope is missing (or CSRF on cookie auth). 404 means not found or hidden. 409 means a conflict (sync, channel and others). 413 means the body is too large. 422 means validation failed. An unusable `Authorization` header never fails a request by itself; the request continues unauthenticated. | `docs.romm.app/latest/developers/api-authentication/` |
| Versioning | There is no `/v1` prefix. The project says the API follows SemVer: breaking changes only in a major release, and minor releases add endpoints and optional fields. | `docs.romm.app/latest/developers/api-reference/` |
| Compression | nginx gzips JSON (`gzip on`, `application/json`) | `docker/nginx/default.conf:74-81` |
| Timeouts | nginx `proxy_read_timeout 300s` on `/api`, with request and response buffering off | nginx template `location /api` |

---

## 2. Authentication

### 2.1 Mechanisms (`HybridAuthBackend`, `backend/handler/auth/hybrid_auth.py`)

The backend tries these in order:

1. **Session cookie** `romm_session` (stored in Redis, default lifetime 14 days via `SESSION_MAX_AGE_SECONDS`). Created by `POST /api/login` with **HTTP Basic** credentials (`backend/endpoints/auth.py:166`), or by the OIDC callback. The 5.4 docs say `POST /api/auth/login` with a form body; that route does not exist in the code. Requests that change state need a CSRF token (`romm_csrftoken` cookie echoed in an `x-csrftoken` header). **The session wins over a bearer header**: if a request carries both, it runs as the cookie's user and CSRF applies (`backend/handler/auth/middleware/csrf_middleware.py:68-71`). A native client should not send the session cookie on REST calls that it authenticates with a bearer token.
2. **`Authorization: Basic`**. The password is checked with bcrypt on every request (about 250 ms, run off the event loop). This exists for WebDAV and feed clients.
3. **`Authorization: Bearer rmm_<64 hex>`** is a **client API token**. The server stores only its SHA-256 hash. Effective scopes = the token's stored scopes ∩ the owner's current scopes. The token can be **bound to a device** (`client_tokens.device_id`), and `last_used_at` and the device's `last_seen` are updated with a debounce (`backend/models/client_token.py`).
4. **`Authorization: Bearer <JWT>`** is an OAuth2 access token (HS256). It only works when `type == "access"`. Its effective scopes = the token's scopes ∩ the user's current scopes.
5. **Kiosk mode** (`KIOSK_MODE`): anonymous callers get the read scopes.

### 2.2 Token endpoints and flows

| Flow | Endpoints | Details |
|---|---|---|
| **OAuth2 password grant** | `POST /api/token` (form: `grant_type=password`, `username`, `password`, `scope="roms.read assets.write ..."`) | Returns `{access_token, refresh_token, token_type:"bearer", expires, refresh_expires}`. The access token lasts **30 min** (`OAUTH_ACCESS_TOKEN_EXPIRE_SECONDS`) and the refresh token **7 days** (`OAUTH_REFRESH_TOKEN_EXPIRE_SECONDS`), per `backend/config/__init__.py:201-207`. Asking for a scope the user lacks returns 403. `client_credentials` returns 400 (a TODO). See `backend/endpoints/auth.py:236-370`. |
| **Refresh** | `POST /api/token` (`grant_type=refresh_token`, `refresh_token`) | **Rotating, single use**: the server keeps the JTI in Redis and consumes it with `GETDEL` (`backend/handler/auth/base_handler.py:571-597`). Reusing a refresh token returns 401. A password change or other account revocation invalidates every token issued before it (`oauth-revoked-before:{username}`). |
| **Client API token (user-created)** | `POST /api/client-tokens {name, scopes[], expires_in: "30d"\|"90d"\|"1y"\|"never"}` (scope `me.write`). Also `GET /api/client-tokens`, `PUT /api/client-tokens/{id}/regenerate`, `DELETE /api/client-tokens/{id}` (a token can always revoke itself). | Limit of **25 tokens per user**. The raw token is shown only once. A device-bound token cannot create tokens. See `backend/endpoints/client_tokens.py`, `backend/utils/client_tokens.py`. |
| **Short-code pairing of an existing token** | The owner calls `POST /api/client-tokens/{id}/pair` and gets an 8-character code (alphabet `A-Z2-9` without ambiguous characters). The device calls `POST /api/client-tokens/exchange {code}` and receives **a new secret for that token** (the old one stops working). `GET /api/client-tokens/pair/{code}/status` checks a code. | The code TTL in the code is **60 s** (`PAIR_CODE_TTL_SECONDS`, `backend/utils/client_tokens.py:22-25`); the 5.4 docs wrongly say 5 min. Exchange is rate limited to **5 per minute per IP**. The resulting token is **not** device-bound. |
| **Device authorization flow (RFC 8628 style, QR)** | 1. The device calls `POST /api/auth/device/init {client_device_identifier, name, client, platform?, client_version?, requested_scopes[]}`. Unauthenticated, rate limited to 10 per minute per IP. Returns `{device_code (64 hex), user_code (8 chars), verification_path:"/pair/device", verification_path_complete:"/pair/device?user_code=…", expires_in:600, interval:5}`. 2. The user opens `verification_path_complete` on a logged-in browser (QR code). The web UI calls `GET /api/auth/device/pending/{user_code}` and then `POST /api/auth/device/approve {user_code, approved_scopes[], device_name?, expires_in?}`, or `/deny`. 3. The device polls `POST /api/auth/device/token {device_code}`. Errors come back as 400 with `detail` = `authorization_pending`, `slow_down`, `access_denied` or `expired_token`. Polling is rate limited to 60 per minute per IP. On success: `{id, access_token: "rmm_…", device_id, scopes[], expires_at}`. | Approval creates or updates a **Device** row, deduplicated by `(user_id, client_device_identifier)`, plus a **device-bound client token**, in one transaction. All state lives in Redis with a 10-minute ceiling. Works with OIDC-only servers, because the approval happens in the browser. See `backend/endpoints/device/auth.py`, `backend/utils/device_auth.py`. **This is the best onboarding flow for a TV, handheld or desktop frontend.** |
| **OIDC** | `GET /api/login/openid` redirects to the provider. `GET /api/oauth/openid` handles the callback and creates a session. | Provides only a browser session; OIDC access tokens are **not** accepted as bearer tokens. Native apps should use the device flow (above) or have the user create a client token. |
| Password reset and invites | `POST /api/forgot-password`, `POST /api/reset-password`, `POST /api/users/invite-link`, `POST /api/users/register` | One-time JTIs in Redis with a 10-minute TTL. |

`DISABLE_USERPASS_LOGIN` (exposed in the heartbeat) is only a UI hint. The server does not enforce it on `/api/token` or Basic auth: a search of `backend/` finds it only in heartbeat code.

### 2.3 Device-bound token semantics (`backend/utils/auth.py`)

- `token_device_id(request)` returns the token's device. Sync routes infer `device_id` from it: `/sync/negotiate`, `/snapshots`, `/channels` and `/play-sessions` POST. **The legacy `/saves` routes do not infer it**: pass `device_id` explicitly, and that needs `devices.write` (upload or update) or `devices.read` (download).
- A bound token only "sees" its own device. Other device IDs answer 404.
- Only bound tokens with `devices.read` may open the `/devices` Socket.IO namespace, or claim and report installs.

### 2.4 Scopes and roles (`backend/handler/auth/constants.py`)

Scopes: `me.read`, `me.write`, `roms.read`, `roms.write`, `roms.user.read`, `roms.user.write`, `platforms.read`, `platforms.write`, `assets.read`, `assets.write`, `devices.read`, `devices.write`, `firmware.read`, `firmware.write`, `collections.read`, `collections.write`, `playlists.read`, `playlists.write`, `users.read`, `users.write`, `tasks.run`, `logs.read`.

Roles: `admin` (bypasses every permission check) and `user`. A user's scopes are projected from their **permission group** plus per-user overrides (`User.oauth_scopes`), so they shrink when the group shrinks. Viewer and editor are now system permission groups. `GET /api/permissions/me` returns the effective grants plus the platform and ROM IDs hidden from the caller.

**Suggested scope set for the frontend:** `me.read roms.read roms.user.read roms.user.write platforms.read assets.read assets.write devices.read devices.write firmware.read collections.read collections.write`. Add `tasks.run` only for an admin "rescan" button.

---

## 3. Feature detection: `GET /api/heartbeat` (public)

`backend/endpoints/heartbeat.py:107`, schema in `backend/endpoints/responses/heartbeat.py`.

- `SYSTEM.VERSION` (for example `5.5.0-beta.1`, or `development`), `SYSTEM.SHOW_SETUP_WIZARD`
- `METADATA_SOURCES.*_API_ENABLED` (IGDB, SS, Moby, SGDB, RA, LaunchBox, Hasheous, Playmatch, TGDB, Flashpoint, HLTB, Demozoo, Pouet, CSDb, Steam, Libretro)
- `FILESYSTEM.FS_PLATFORMS`, `FS_PLATFORM_SLUGS`, `TITLE_ID_EXTRACTION_ENABLED` (true when the sigil binding is present; that binding also powers save conversion)
- `EMULATION.*` (web player toggles, EmulatorJS cores per platform)
- `FRONTEND.DISABLE_USERPASS_LOGIN`, `OIDC.{ENABLED, AUTOLOGIN, PROVIDER, RP_INITIATED_LOGOUT}`
- `NOTIFICATIONS.{EMAIL_ENABLED, EMAILS_RESET_LINKS}`
- `DEVICE_INSTALL.{ENABLED, EXCLUDED_PLATFORM_SLUGS}`
- `CONVERTO.ENABLED` (on-the-fly ROM format conversion on download)
- **`SAVE_SYNC.{SNAPSHOT_RETENTION, SNAPSHOT_BRANCH_LIFETIME_DAYS}`**: present only on 5.5 and later, so it works as a snapshots/channels capability flag
- `ROM_PATCHER.SUPPORTED_EXTENSIONS`, `TASKS.*` (scheduled rescan cron and others)

Also available: `GET /api/heartbeat/metadata/{source}` (public, 20 requests per minute per IP) and `GET /api/config` (public: platform bindings and versions, exclusions, EmulatorJS settings, scan priorities). `GET /api/users/me` returns the user, `ra_username`, `ra_progression`, `ui_settings` (free-form JSON) and `current_device_id`.

---

## 4. Library endpoints

### 4.1 Platforms

| Method and path | Scope | Purpose / key params | Response |
|---|---|---|---|
| `GET /platforms` | platforms.read | All visible platforms. `updated_after` (ISO with timezone). **Not paginated.** | `PlatformSchema[]`: `id, slug, fs_slug, name, custom_name, display_name…, rom_count, igdb_id/ss_id/ra_id/…, category, generation, family_*, url_logo, firmware[] (FirmwareSchema), fs_size_bytes, missing_from_fs, created_at, updated_at` (`backend/endpoints/responses/platform.py`) |
| `GET /platforms/identifiers` | platforms.read | All visible platform IDs, for detecting deletions | `int[]` |
| `GET /platforms/{id}` | platforms.read | One platform | `PlatformSchema` |
| `GET /platforms/supported`, `/platforms/filesystem` | platforms.read | Catalogue of supported slugs and the folders on disk | |

### 4.2 ROMs

`GET /api/roms` (`backend/endpoints/roms/__init__.py:632`) is the main list endpoint.

- **Paging:** `limit` (≤10,000) and `offset`. Response `CustomLimitOffsetPage<SimpleRomSchema>` = `{items,total,limit,offset,char_index,rom_id_index}`.
- **Incremental refresh:** `updated_after=<ISO datetime>` filters on `Rom.updated_at > x` (`backend/handler/database/roms_handler.py:1677`). `Rom.updated_at` moves on any row update, because SQLAlchemy `onupdate` also fires on the bulk `update()` scans use. So a rescan or metadata refresh bumps many rows (`backend/models/base.py:134-142`).
- **Snapshotting a list:** `with_rom_id_index=true` (the default) returns **every matching ID in order** and makes `total` free. `rom_ids=1&rom_ids=2…` (up to **500** per call, `MAX_ROM_IDS_PER_QUERY`, `backend/utils/validation.py:25`) loads exactly those ROMs in that order. This avoids unstable offset paging over a list that is changing. Turn off `with_char_index`, `with_rom_id_index` and `with_total` when you do not need them. `with_provider_metadata=false` drops the large raw `igdb_metadata`, `ss_metadata` and similar blobs. `with_files=true` adds `files[]` with hashes.
- **Sorting:** `order_by=<any Rom column, e.g. name, updated_at, created_at, fs_size_bytes, id> | <RomUser column, e.g. last_played, rating> | <metadata column, e.g. first_release_date, average_rating>`, plus `order_dir=asc|desc`. An unknown field falls back to `name` (`_resolve_gallery_sort_key`, `roms_handler.py:661`). A search of three or more characters is ranked by relevance when `order_by` is empty.
- **Filters** (`RomFilterParams`, `backend/handler/database/rom_filters.py:123`):
  - `search_term`: name, file name and aliases. A CRC, MD5 or SHA-1 value also finds by hash. Separate alternatives with `|`.
  - Scope: `platform_ids[]` with `platforms_logic=any|none`, `collection_id`, `smart_collection_id`, `virtual_collection_id`.
  - Booleans: `matched`, `favorite`, `duplicate`, `last_played`, `playable`, `missing`, `physical`, `has_ra`, `has_saves`, `has_states`, `verified`, `has_soundtrack`.
  - Grouping: `group_by_meta_id` (one entry per game, with the other versions in `sibling_roms`).
  - Multi-value with `_logic` any/all/none: `genres`, `franchises`, `collections`, `companies`, `publishers`, `developers`, `age_ratings`, `statuses`, `regions`, `languages`, `player_counts`, `metadata_providers`, `tags`.
  - `hltb_*_min/max`, `released_days[]` (`M-D`) with `released_before_year`.

| Method and path | Scope | Purpose | Notes |
|---|---|---|---|
| `GET /roms/identifiers` | roms.read | Every visible ROM ID | **Deletion and hide detection**: diff against the local cache |
| `GET /roms/{id}` | roms.read (open if `DISABLE_DOWNLOAD_ENDPOINT_AUTH`) | `DetailedRomSchema` | Adds `user_saves`, `user_states`, `all_user_saves/states` (including other users' public ones), `user_screenshots`, `all_user_screenshots`, `user_collections`, `all_user_notes`, `download_formats`, and in 5.5 also `user_channels`, `channel_file_id` and `snapshot_save_ids` (`backend/endpoints/responses/rom.py:777-800`) |
| `GET /roms/{id}/simple` | roms.read | `SimpleRomSchema` without the per-user asset lists | |
| `GET /roms/by-hash?crc_hash=&md5_hash=&sha1_hash=&ra_hash=` | roms.read | Identify a local file against the server | Matches the ROM's or any of its files' hashes (`roms/__init__.py:1323`) |
| `GET /roms/by-metadata-provider?igdb_id=…` | roms.read | Look up by IGDB, Moby, SS, RA, LaunchBox, Hasheous, TGDB, Flashpoint, HLTB or Steam ID | |
| `GET /roms/random`, `/roms/{id}/similar`, `/recommendations` | roms.read | Discovery rails | |
| `GET /roms/filters`, `/roms/filter-values` | roms.read | Values for filter dropdowns | |
| `PUT /roms/{id}/props` | roms.user.write | Per-user data (§4.4) | |
| `PUT /roms/{id}/identity` | roms.write | Client-supplied `title_id`, `save_target`, `save_target_layout` for ROMs the server cannot parse | |
| `GET /roms/{file_id}/files` | roms.read | One `RomFileSchema` | |
| `GET/PUT /roms/{rom_id}/files/{file_id}/progress` | roms.read / roms.user.write | Reading progress for manuals and walkthroughs (`progress`, `last_page`, `finished`) | |
| `GET/POST/PUT/DELETE /roms/{id}/notes…` | roms.read / roms.user.write | Per-user notes: `title, content, is_public, tags` | `backend/endpoints/roms/notes.py` |

**Key `RomSchema` fields** (`backend/endpoints/responses/rom.py:404-622`):

- **IDs:** `id`, provider IDs (`igdb_id, sgdb_id, moby_id, ss_id, ra_id, launchbox_id, hasheous_id, tgdb_id, flashpoint_id, hltb_id, demozoo_id, pouet_id, csdb_id, steam_id, gamelist_id, libretro_id`).
- **Platform:** `platform_id, platform_slug, platform_fs_slug, platform_display_name`.
- **Files on disk:** `fs_name, fs_name_no_tags, fs_name_no_ext, fs_extension, fs_path, fs_size_bytes, full_path`.
- **Text metadata:** `name, name_sort_key, slug, summary, alternative_names[]`. `metadatum` is the merged record: `genres, franchises, collections, companies, publishers, developers, game_modes, age_ratings, player_count, first_release_date (epoch ms), average_rating`.
- **Raw provider metadata:** `igdb_metadata`, `ss_metadata`, `launchbox_metadata`, `hltb_metadata`, `ra_metadata`, … plus `manual_metadata`.
- **Media:** `path_cover_small`, `path_cover_large`, `url_cover`, `merged_screenshots[]`, `path_video`, `youtube_video_id`, `has_manual`, `path_manual`, `url_manual`, `has_soundtrack`.
- **Release tags:** `revision, version, regions[], languages[], tags[]`.
- **Hashes and identity:** `crc_hash, md5_hash, sha1_hash, ra_hash, title_id, save_target, save_target_layout`.
- **Multi-file shape:** `has_simple_single_file, has_nested_single_file, has_multiple_files`.
- **Availability:** `missing_from_fs, is_physical, has_file_on_disk`, plus `is_identified` and `is_unidentified`.
- **Per-user and related:** `rom_user` (§4.4), `merged_ra_metadata` (achievements), `files[]`, `sibling_roms[]`, `created_at`, `updated_at`.

**Media URLs.** Covers, screenshots, manuals and videos fetched by the scanner live under `/assets/romm/resources/roms/...`. nginx serves them **without auth** and with cache headers. Cover paths carry `?ts=<rom.updated_at>` as a cache-buster (`backend/models/rom.py:1286-1308`, nginx `location /assets/romm/resources/`). The media types the scanner can store (ScreenScraper, gamelist, LaunchBox) are `bezel, box2d, box2d_back, box2d_side, box3d, miximage, miximage_v2, physical, screenshot, title_screen, marquee, logo, fanart, video, video_normalized, manual` (`backend/config/config_manager.py:344`). Their paths sit inside the provider metadata dicts.

**`RomFileSchema`:** `id, rom_id, file_name, file_path, file_size_bytes, full_path, is_top_level, missing_from_fs, last_modified, crc_hash, md5_hash, sha1_hash, ra_hash, chd_sha1_hash, archive_members, category (game|dlc|hack|manual|walkthrough|patch|update|mod|demo|translation|prototype|cheat|soundtrack|screenshot)`.

### 4.3 Downloads

| Method and path | Behaviour |
|---|---|
| `GET /roms/{id}/content/{file_name}?file_ids=1,2&hidden_folder=&purpose=download\|play&format=zso,iso` | **Single file:** nginx `X-Accel-Redirect`, so **HTTP Range and resume work**. **Multi-file ROM:** a zip streamed by nginx mod_zip, with a generated `.m3u` for multi-disc sets. A request **with a `Range` header** makes the server build (once) and serve a **cached zip**, which makes multi-file downloads resumable (`roms/__init__.py:1645-1880`, `backend/utils/zip_cache.py:177`). `file_ids` picks a subset of files (game, update, DLC). `format=` asks for conversion via rom-converto (200, or 202 with `Retry-After` while it converts, or 406). `HEAD` on the same path reports size and type without converting. |
| `GET /roms/{file_id}/files/content/{file_name}` | One `RomFile` by ID, served through X-Accel (Range works). Simplest way to mirror multi-file ROMs file by file. |
| `GET /roms/download?rom_ids=1,2\|platform_id=\|collection_id=…&filename=` | Bulk zip of many ROMs |
| `GET /firmware`, `/firmware/identifiers`, `/firmware/{id}`, `HEAD/GET /firmware/{id}/content/{file_name}` | BIOS and firmware per platform (`FirmwareSchema`: `file_name, file_size_bytes, crc_hash, md5_hash, sha1_hash, is_verified, missing_from_fs…`). `platform_id` and `missing` filters. No `updated_after`. |
| Feeds `GET /feeds/{tinfoil,webrcade,pkgi/*,pkgj/*,fpkgi/{slug},kekatsu/{slug}}` | Homebrew installer feeds. These need Basic or bearer auth unless `DISABLE_DOWNLOAD_ENDPOINT_AUTH=true`. |
| `GET /api/sync/retroarch/roms/...` (WebDAV, read-only) | Browse ROMs over WebDAV (`backend/endpoints/sync/retroarch.py:1`) |

Upload (admin-ish, `roms.write`): chunked `POST /roms/upload/start`, then `PUT /roms/upload/{id}`, then `POST …/complete` or `…/cancel`.

### 4.4 User-specific ROM data (`RomUser`, `backend/models/rom.py:1674`)

`PUT /api/roms/{id}/props` (`roms/__init__.py:2675`). The body is a partial `RomUserData` (`roms/__init__.py:440`) with these fields:

| Field | Type / range |
|---|---|
| `is_main_sibling` | bool |
| `backlogged` | bool |
| `now_playing` | bool |
| `hidden` | bool |
| `rating` | 0–10 |
| `difficulty` | 0–10 |
| `completion` | 0–100 |
| `status` | `incomplete \| finished \| completed_100 \| retired \| never_playing` |
| `pinned_media` | list of media keys |

Query flags: `update_last_played=true` or `remove_last_played=true`. The response is a `RomUserSchema` with `last_played`, `created_at` and `updated_at`. **Last write wins, with no version check.** `last_played` is also set when a save or state is uploaded.

**Favorites** are a regular collection with `is_favorite=true` that the client creates (`POST /api/collections?is_favorite=true`, `backend/endpoints/collections.py:211`). Add ROMs to it with `POST /collections/{id}/roms`. The `favorite` ROM filter reads it.

### 4.5 Collections (`backend/endpoints/collections.py`, `backend/models/collection.py`)

| Kind | List | Detail | Write | Notes |
|---|---|---|---|---|
| Regular (hand-picked) | `GET /collections?updated_after=` | `GET /collections/{id}` | `POST /collections`, `PUT /collections/{id}`, `PUT …/visibility`, `POST/DELETE /collections/{id}/roms` (body `rom_ids`), `DELETE` | Schema includes **`rom_ids: set[int]`**, `is_public`, `is_favorite`, `user_id`, `owner_username`, covers, `created_at`, `updated_at`. Adding or removing ROMs **bumps `updated_at`** (`backend/handler/database/collections_handler.py:236-266`), so `updated_after` catches membership changes. Lists the caller's collections plus other users' public ones. |
| Smart (saved filter) | `GET /collections/smart?updated_after=` | `GET /collections/smart/{id}` | `POST /collections/smart`, `PUT`, `DELETE` | `filter_criteria` (a `RomFilterParams` dict), `filter_summary`, and cached `rom_ids` |
| Virtual (auto, from metadata) | `GET /collections/virtual?type=genre\|franchise\|collection\|mode\|company\|publisher\|developer\|all&limit=` | `GET /collections/virtual/{id}` | read-only | `id` is a string |
| All kinds | `GET /collections/identifiers`, `/collections/smart/identifiers`, `/collections/virtual/identifiers` | | | For detecting deletions |

---

## 5. Saves, states and screenshots: the data model

There are **two save-sync generations** in the codebase, plus a third (WebDAV) transport that maps onto them.

### 5.1 Tables (`backend/models/assets.py`)

`BaseAsset` (every asset): `id, file_name, file_name_no_tags, file_name_no_ext, file_extension, file_path, file_size_bytes, missing_from_fs, created_at, updated_at`, plus the computed `download_path = /api/{saves|states|screenshots}/{id}/content?timestamp=…&name=…`.

`ChannelContent` (Save and State) adds:

- `rom_id`, which is **nullable** with `ON DELETE SET NULL`. A detached row reattaches when a rescan finds the same file.
- `user_id`.
- `channel_id` (5.5).
- **`content_hash`**: MD5 of the bytes. For a zip it is the MD5 of the sorted lines `"<entry name>:<entry md5>"` joined by `\n` (`backend/handler/filesystem/assets_handler.py:225-251`, `backend/handler/filesystem/base_handler.py:511`). 32 hex characters.

**Save** (`saves` table):

| Column | Meaning |
|---|---|
| `emulator` | ≤50 characters. Also used as a folder name, so it must be a valid folder name. |
| **`slot`** | Exact-match string. `autosave` is the conventional default. |
| `identity_hash` | Content hash without RTC/clock members, so a clock tick alone does not read as a change (5.5) |
| `shape` | `SINGLE\|MULTI\|FOLDER` (5.5) |
| `format` | `native\|neutral` (5.5) |
| `emulator_version`, `core`, `core_version` | What wrote the save |
| **`origin_device_id`** | The device that uploaded it |
| `is_public` | Sharing with other users |
| `is_favorite`, `labels[]` | Owner-only annotations, at most 20 labels |
| `device_syncs` | Relationship to `DeviceSaveSync` |

**State** (`states` table): `emulator, core, emulator_version, core_version, origin_device_id, is_public, is_favorite, labels, disc_file_id` (the disc mounted when the state was taken). **There is no slot column in the legacy model.** A state is keyed by file name and is **overwritten in place** on re-upload (`backend/handler/asset_store.py:84-142`), with no history.

**Screenshot** (`screenshots` table): `rom_id, user_id, is_gallery, is_public`, and either `save_id` or `state_id` (thumbnail captured with a save or state; unique), or neither (gallery). Screenshots have **no content hash**. A save or state finds its thumbnail by matching the file-name stem.

**DeviceSaveSync** (`device_save_sync`, PK `(device_id, save_id)`): `last_synced_at`, `is_untracked`, `last_sync_hash` (the device's copy at the last sync), `last_sync_server_hash` (the server's copy at that time). This is the per-device **three-way-merge baseline** (`backend/models/device_save_sync.py`).

**DeletedAsset** (`deleted_assets`, unique `(user_id, rom_id, slot)`): `content_hashes[]` (up to 100) and `removed_at{hash: iso}`. These are **tombstones** for versions a slot lost, so a device still holding one gets `delete` or `download` instead of re-uploading it (`backend/models/deleted_asset.py`).

**MemoryCard / MemoryCardVersion**: per-user, per-emulator memory cards that are not tied to a ROM (for example a PCSX2 folder card or a Dolphin card). Each card keeps a version history, `content_hash`, `is_public`, and a size limit of 256 MiB. Routes are under `/api/memory-cards` (`backend/endpoints/memory_cards.py`). They are built mainly for server-side streaming.

**Storage on disk:** `/romm/assets/users/{user}/…/{platform_fs_slug}/{rom_id}/{saves|states|screenshots}/{emulator}/`. A slotted save version gets a datetime tag in **server local time**: `Name [YYYY-MM-DD_HH-MM-SS-mmm].srm` (`backend/utils/uploads.py:28-32`). The tag is reserved in Redis so concurrent uploads never collide (`backend/handler/asset_store.py:51-81`).

### 5.2 Generation 1 (5.4+): slot-versioned saves, per-device baselines and negotiation

**Pairing key:** `(rom_id, slot)`. The newest row in a slot is the "current" version, and older rows are history. With `emulators=[...]` in negotiate, the client only sees saves written by those emulators.

**Retention:** a slot is pruned to `min(MAX_SAVES_PER_SLOT=50, autocleanup_limit if autocleanup)`, **per lineage** (emulator plus extension). Pruned versions are recorded as tombstones. A `null` slot is an "archival" save that is never paired and never pruned (`backend/endpoints/saves.py:163-170`, `backend/handler/asset_store.py:246`, `backend/config/__init__.py:497`).

| Method and path | Scope | Purpose / params | Response |
|---|---|---|---|
| `POST /saves?rom_id=&slot=&emulator=&emulator_version=&core=&core_version=&device_id=&content_hash=&session_id=&overwrite=false&autocleanup=&autocleanup_limit=10` (multipart: `saveFile`, optional `screenshotFile`) | assets.write (+devices.write with `device_id`) | Upload. With a `slot`, the stored name gets a datetime tag. If the same content already exists in the slot, no new row is created and that version is **promoted to slot head** (idempotent retry). With `device_id` and `overwrite=false`: **409** "Slot has a newer save since your last sync" when the slot moved past this device's baseline. That includes a device's **first** upload into a slot another device filled. `content_hash` is recorded as the device's baseline. | `SaveSchema` (`backend/endpoints/saves.py:347-672`) |
| `GET /saves?rom_id=&rom_ids[]=(≤500)&platform_id=&slot=&device_id=` | assets.read | All of the caller's saves. **No pagination and no `updated_after`.** With `device_id`, each save includes `device_syncs[]` (`device_id, device_name, last_synced_at, is_untracked, is_current`). | `SaveSchema[]` |
| `GET /saves/identifiers` | assets.read | All save IDs, for detecting deletions | `int[]` |
| `GET /saves/summary?rom_id=` | assets.read | Per-slot `{slot,count,latest}` | |
| `GET /saves/{id}?device_id=` | assets.read | One save (owner only) | |
| `GET /saves/{id}/content?device_id=&session_id=&optimistic=true&core=&option=k:v&profile=&companion=` | assets.read (+devices.read) | Download. With `optimistic=true` the device is marked synced as soon as the file is served. **With `core=` (5.5, needs sigil) the server converts the stored save into the files that emulator or core reads.** One file comes back raw with its relative path in `X-Save-Path`; several come back as a zip. | bytes |
| `POST /saves/{id}/content?core=&container_path=` (multipart `container`) (5.5) | assets.read | Merge one game's save into the client's shared memory card or volume (PS1, PS2, GC cards) and return the card | bytes |
| `GET /saves/layouts?platform=` (5.5) | assets.read | Sigil layouts (core IDs, options, profiles) a save can be converted to | `SaveLayoutSchema[]` |
| `POST /saves/{id}/downloaded {device_id, content_hash?}` | devices.write | Confirm a non-optimistic download and record the baseline | |
| `PUT /saves/{id}?device_id=&content_hash=` (multipart) | assets.write | Replace a save's bytes in place. **No conflict guard.** Answers 409 if a channel holds the save. | |
| `PUT /saves/{id}/visibility\|favorite\|labels\|file-name`, `POST /saves/delete {saves:[ids]}` | assets.write | Annotations, rename and delete. Deleting a slotted save records a tombstone. Deleting a channel-held save answers 409. | |
| `POST /saves/{id}/track\|untrack {device_id}` | devices.write | Exclude a save from a device's sync | |
| `POST /sync/negotiate` | assets.read + devices.read | See below | `SyncNegotiateResponse` |
| `POST /sync/sessions/{id}/complete {operations_completed, operations_failed, play_sessions[]?}` | devices.write (+roms.user.write for play sessions) | Close the session and optionally ingest playtime | `{session, play_session_ingest}` |
| `GET /sync/sessions?device_id=&limit&offset`, `GET /sync/sessions/{id}` | devices.read | Audit trail | `SyncSessionSchema` |

**`POST /api/sync/negotiate`** (`backend/endpoints/sync/__init__.py:199-523`). Request body:

```json
{ "device_id": "uuid (optional with a device-bound token)",
  "saves": [{ "rom_id": 1234, "file_name": "x.srm", "slot": "autosave", "emulator": "snes9x",
              "content_hash": "<md5>", "updated_at": "2026-04-18T09:42:01Z", "file_size_bytes": 8192 }],
  "rom_ids": [1234],          // read-only scope, at most 500
  "restore_unlisted": false,  // re-offer server saves this device synced before but no longer lists
  "emulators": ["snes9x"],    // only pair or offer saves these emulators wrote
  "cores": ["snes9x"] }       // 5.5: snapshot saves recorded with a core are offered only to clients listing it
```

The response is `{session_id, operations[], total_upload, total_download, total_conflict, total_no_op, total_delete}`. Each operation is `{action: upload|download|conflict|delete|no_op, rom_id, save_id, file_name, slot, emulator, reason, server_updated_at, server_content_hash}` (`backend/endpoints/responses/sync.py`).

The decision logic is in `backend/handler/sync/comparison.py`:

1. Equal hashes give `no_op`. The baseline is recorded.
2. A client hash that matches a **tombstoned** version written before its removal gives `download`, or `delete` if the slot is now empty.
3. **5.5 channel-backed slot:** a client hash equal to a past current gives `download`. Equal to a **branch** gives `conflict`. If the device holds the current, `upload`; otherwise `conflict`.
4. Otherwise a **three-way comparison** against the `DeviceSaveSync` baseline (timestamps plus the hash baselines `last_sync_hash` and `last_sync_server_hash`, which can only *remove* a conflict). Both sides changed gives `conflict`; one side changed gives `upload` or `download`.
5. With no baseline, compare timestamps. Equal timestamps with different hashes give `conflict`.
6. A server save the device synced before and no longer lists is treated as **deleted on the device** and not offered, unless `restore_unlisted` is set.

**The server does not resolve conflicts.** It reports them, emits a `sync:conflict` socket event to the user's browser sessions, and the client decides. The documented safe pattern is to upload the local copy as a `null`-slot (archival) save. Negotiate covers **saves only, not states**. Every negotiate opens a `SyncSession` (`PENDING → IN_PROGRESS → COMPLETED|FAILED|CANCELLED`). Sessions nobody completes are failed after 24 hours by a scheduled cleanup.

### 5.3 Generation 2 (5.5+): channels and snapshots (content-addressed, history, branches)

Overview from `docs/BACKEND_ARCHITECTURE.md` §7.6a. Code is in `backend/models/channel.py`, `backend/models/snapshot.py`, `backend/models/device_channel_sync.py`, `backend/handler/snapshots/*`, `backend/endpoints/channels.py` and `backend/endpoints/snapshots.py`.

- **Channel:** one playthrough of **one ROM file**. Key: `id` (UUIDv7, **the client can choose it**, so a channel made offline keeps its ID), `user_id`, `rom_id`, `platform_id`, `target_file_hash` (the ROM file's **SHA-1**) or `target_file_name` + `target_file_size` when the file is not hashed, `label` (≤255; a legacy slot `autosave` or `default` maps to label `default`, any other slot to a label of the same name), `current_snapshot_id`, `is_hardcore`, `is_public`. Because the key is the file hash, a channel survives ROM deletion: it is detached and can be re-attached with `POST /channels/{id}/attach` or by a rescan that finds the same SHA-1.
- **Snapshot:** an immutable checkpoint of **an optional save plus a bank of states** `{core: {slot: state}}`. Fields: `id, kind (channel|branch|archival), parent_snapshot_id, channel_id, user_id, author_user_id, origin_device_id, rom_id, rom_sha1, save_target, emulator, is_hardcore, is_public, digest` (SHA-256 over canonical JSON of the resolved content, returned as `"sha256:<hex>"`; see `backend/handler/snapshots/manifest.py:79-97`), and `created_at`. **Saves and states held by a snapshot are immutable**: legacy writes to them answer 409, and 423 over WebDAV.
- **SnapshotPin** `(snapshot_id, user_id)` keeps a snapshot from being pruned.
- **DeviceChannelSync** `(device_id, channel_id)`: `base_snapshot_id` (the snapshot the device **holds**), `latest_known_id` (the current the device last saw in a feed), and `synced_at`. This is the server-side knowledge of what each device holds.
- **Retention:** each push keeps the newest `SNAPSHOT_RETENTION` (10) snapshots per channel, excluding pinned ones. Branches expire after `SNAPSHOT_BRANCH_LIFETIME_DAYS` (30). Deleting a channel keeps its current and pinned snapshots as `archival` (`backend/config/__init__.py:499-503`).

| Method and path | Scope | Purpose | Notes |
|---|---|---|---|
| `GET /channels?rom_file_id=…&rom_file_id=…&channel_id=…&detached_platform_id=&device_id=` | assets.read | The caller's channels on those files (empty ones included), plus public channels named by ID, each with its **current snapshot inline** | Listing with a device records `latest_known_id` for that device. **There is no "all my channels" or "changed since" query**: the client asks by ROM file ID. |
| `POST /channels {rom_file_id, label, id?}` | assets.write | Create an empty channel. 409 if the ID is taken. | |
| `PATCH /channels/{id} {label?, is_public?}` | assets.write | Rename or share (owner only). A public channel is **readable and writable by every user**. | |
| `POST /channels/{id}/attach {rom_file_id}` | assets.write | Re-attach a detached channel to a file on the same platform | |
| `DELETE /channels/{id}/held?device_id=` | assets.read | Forget what this device holds | |
| `DELETE /channels/{id}` | assets.write | Delete. Current and pinned snapshots become archival. | |
| `GET /snapshots?channel_id=&save_target=&limit≤100&cursor=<last id>&device_id=` | assets.read | Channel history, newest first. **Cursor-paginated.** | |
| `GET /snapshots/{id}?hold=true&device_id=` | assets.read | One snapshot. `hold=true` records that the device now holds it (call this after applying a download). | |
| `POST /snapshots?device_id=` | assets.write | **Push** (multipart). See below. | 201 created / **200 unchanged** / **409 branched** / 400 `{missing:[…]}` |
| `PATCH /snapshots/{id} {is_pinned?, is_public?}` | assets.write | Pin (any reader) or share an archival snapshot (owner) | |

**Push protocol** (`backend/endpoints/snapshots.py:634-744`, `backend/handler/snapshots/write.py`):

- The multipart part `manifest` carries JSON:

  ```json
  { "rom_file_id": 5678, "channel_id": "uuid?", "label": "default?",
    "expected_current_id": 41,          // optimistic concurrency; null = "expect empty channel"; omitted = inferred
    "parent_snapshot_id": 41,
    "save": { "hash": "<md5>", "shape": "SINGLE|MULTI|FOLDER", "format": "native|neutral" }  // or {"copy_of": <save id>}; omit = carry the parent's; null = no save
    "states": { "<core>": { "<slot>": "<md5>" } },   // a listed core replaces the parent's bank for that core; {} deletes it
    "is_hardcore": false, "approve_hardcore_downgrade": false,
    "emulator": "…", "emulator_version": "…", "core": "…", "core_version": "…" }
  ```

- Content parts: `save`, `state:<core>:<slot>`. Screenshot parts: `save_screenshot`, `state:<core>:<slot>:screenshot`. A MULTI or FOLDER save travels as a zip. **Content is deduplicated by hash**: send the manifest first, and the server answers **400 `{missing:["save","state:snes9x:1"]}`** for content it lacks. Re-send with only those parts. Reuse only looks inside the same channel.
- When `expected_current_id` is omitted, the server infers it from the parent, the snapshot the device holds, or the current the device last learned (`ManifestPayload`, `backend/endpoints/snapshots.py:124-131`).
- **Conflict handling server-side:** a stale push is **never lost**. It is stored as a `branch` snapshot and answered **409 `SnapshotConflictSchema {current, branch, reason: moved|moved_from_older}`**, so the client can show both and choose. A push whose content equals the current answers 200 unchanged. The comparison uses the **identity hash**, which ignores RTC/clock members and, for Pokémon carts, scratch RAM when sigil knows the platform (`backend/handler/snapshots/hashing.py`). A hardcore channel refuses a softcore current unless `approve_hardcore_downgrade` is set; a hardcore snapshot holds no states.
- Shared memory cards (PS1, PS2, GameCube) are cut down to the one game's neutral unit before the write (`backend/handler/snapshots/shared_card.py`).
- **Legacy bridge:** a slotted `POST /saves` into a slot whose channel has a current becomes the next snapshot and carries the parent's states forward (`backend/handler/snapshots/bridge.py`). Negotiate becomes channel-aware (§5.2 step 3). The two APIs stay consistent.

**`SnapshotSchema`** (`backend/endpoints/responses/snapshots.py`): `id, digest, kind, parent_snapshot_id, channel_id, author_user_id, device{id,name,client,is_own}, emulator, rom_id, rom_sha1, save_target, is_hardcore, is_pinned, pin_count, is_public, created_at, held_by[{device, synced_at}], save{id,file_name,file_size_bytes,content_hash,identity_hash,shape,format,emulator,emulator_version,core,core_version,download_path,screenshot}, states{core:{slot:{id,file_name,file_size_bytes,content_hash,emulator_version,core_version,download_path,screenshot}}}, thumbnail`. Bytes download through `GET /saves/{id}/content` and `GET /states/{id}/content`.

**`ChannelSchema`:** `id, label, is_public, is_hardcore, is_own, owner_username, current_snapshot_id, rom_id, rom_file_id, created_at, updated_at, current (SnapshotSchema|null), snapshot_count`.

### 5.4 States (legacy routes)

| Method and path | Scope | Notes |
|---|---|---|
| `POST /states?rom_id=&emulator=&emulator_version=&core=&core_version=&device_id=` (multipart `stateFile`, `screenshotFile`) | assets.write | Upsert by file name. **No version history and no conflict check.** 409 if a channel holds it (`backend/endpoints/states.py:111`). |
| `GET /states?rom_id=&rom_ids[]=&platform_id=` | assets.read | All of the caller's states, unpaginated. `StateSchema` includes `content_hash` (state hashing arrived in migration 0151, 5.4), `channel_id`, `core`, `origin_device_id`, `updated_at`. |
| `GET /states/identifiers`, `GET /states/{id}`, `GET /states/{id}/content` | assets.read | |
| `PUT /states/{id}`, `PUT …/visibility\|favorite\|labels\|file-name`, `POST /states/delete` | assets.write | |

States sync with real history, slots and conflict handling **only exists through snapshots** (the `{core:{slot}}` bank) on 5.5.

### 5.5 Screenshots

`POST /screenshots?rom_id=` (multipart `screenshotFile`, gallery screenshot), `GET /screenshots/{id}/content`, `PUT /screenshots/{id}` (`is_public`), `DELETE /screenshots/{id}`. There is **no list endpoint**: a ROM's screenshots come from `GET /roms/{id}` (`user_screenshots`, `all_user_screenshots`). Save and state thumbnails are attached through the upload calls (`backend/endpoints/screenshots.py`).

### 5.6 RetroArch Cloud Sync (WebDAV) transport

`/api/sync/retroarch/` supports `OPTIONS, PROPFIND, GET, HEAD, PUT, DELETE, MKCOL, MOVE, COPY, LOCK, UNLOCK`. Authentication is Basic or any other credential; `assets.read` is needed to read and `assets.write` to write. RetroArch diffs a JSON `manifest.server` of `{path, MD5}` entries.

- `saves/<core>/<game>.srm` maps to the `autosave` slot of the ROM matched **by file name**.
- `states/` maps to states.
- `config/`, `thumbnails/` and `system/` are stored as **opaque per-user blobs**.
- PPSSPP `SAVEDATA` folders are zipped per folder.
- Each manifest fetch registers or refreshes one `client="retroarch"` device per user.

Sources: `docs/BACKEND_ARCHITECTURE.md` §7.7, `backend/endpoints/sync/retroarch.py`, `backend/handler/sync/retroarch/sync_handler.py:66-72`. This transport is useful as a fallback or for interoperating with a stock RetroArch on the same account. The `config/` blob area could also hold frontend settings files per user. That is a workaround, not a designed API.

---

## 6. Devices, play sessions, activity, installs

| Method and path | Scope | Purpose |
|---|---|---|
| `POST /devices {name, platform, client, client_version, ip_address, mac_address, hostname, sync_mode: api\|file_transfer\|push_pull, sync_config, capabilities:{remote_install:true}, allow_existing=true, allow_duplicate=false, reset_syncs=false}` | devices.write | Register. **Idempotent by fingerprint**: an existing device with the same MAC, or the same hostname plus platform, returns 200. The device ID is a UUID string (`backend/endpoints/device/__init__.py:98`). The device flow (§2.2) also creates devices, deduplicated by `client_device_identifier`. |
| `GET /devices`, `GET/PUT/DELETE /devices/{id}` | devices.read / write | `DeviceSchema`: `id, name, platform, client, client_version, ip, mac, hostname, client_device_identifier, sync_mode, sync_enabled, sync_config (secrets masked), capabilities, last_seen`. `sync_enabled=false` makes negotiate answer 400. Deleting a device revokes its bound tokens and closes their sockets; its saves remain. |
| `GET /devices/online` | devices.read | Devices with an open `/devices` socket or an install claim in the last 90 s |
| `POST /devices/{id}/installs {rom_id}`, `GET …/installs`, `POST …/installs/claim`, `PUT …/installs/{rid} {status: done\|already_installed\|failed, reason}`, `DELETE …/installs/{rid}`, `GET /roms/{id}/installs` | devices.* + roms.read | **"Send to device"** queue, stored in Redis with a TTL of 2 days. Only a bound token may claim or report. The request carries `file_ids` to download (`docs/BACKEND_ARCHITECTURE.md` §9 Devices, `backend/endpoints/device/install.py`). |
| `POST /play-sessions {device_id?, sessions:[{rom_id, save_slot?, start_time, end_time, duration_ms}]}` | roms.user.write | Batch ingest, at most 100 per call. Times are truncated to whole seconds. **Idempotent** on the unique key `(user_id, device_id, rom_id, start_time)`, so a duplicate is reported as `skipped` (`backend/endpoints/play_sessions.py`, `backend/models/play_session.py`). |
| `GET /play-sessions?rom_id=&device_id=&start_after=&end_before=&limit&offset` | roms.user.read (+devices.read unless the caller reads its own device) | Raw sessions. **There is no aggregated "total playtime per ROM" endpoint**: the client sums them. A time window ignores `limit`. |
| `DELETE /play-sessions/{id}` | roms.user.write | |
| `POST /activity/heartbeat {rom_id, device_id}` / `DELETE /activity/heartbeat?device_id=` | roms.user.write | "Now playing" presence. Kept in Redis with a **90 s TTL**, so send a heartbeat roughly every 60 s. Emits `activity:update` to users who can see the ROM (`backend/handler/activity_handler.py:52`). |
| `GET /activity`, `GET /activity/rom/{id}` | roms.user.read | Everyone's current activity |
| `POST /sync/devices/{id}/push-pull` | devices.write | Server-initiated SSH push/pull (`push_pull` mode). The docs call it work in progress (`docs.romm.app/latest/developers/ssh-sync/`). |

---

## 7. Real-time and change notification

| Channel | Who can use it | What it carries |
|---|---|---|
| Socket.IO `/ws/socket.io`, default namespace | **Session cookie only** (`get_session_from_environ`, `backend/utils/auth.py:95`). A socket without a session still connects but joins no `user:{id}` room. | `scan:scanning_platform`, `scan:scanning_rom` (a full `SimpleRomSchema` plus `is_new`), `scan:update_stats`, `scan:done`, `scan:done_ko` (broadcast to every socket); `notifications:new`, `notifications:read`, `notifications:dismissed`; `sync:started`, `sync:progress`, `sync:completed`, `sync:conflict`, `sync:error`; `activity:update`, `activity:clear`, `activity:refresh`; `install:updated`; `permissions:changed`; `ra:synced`; `streaming:*`; `logs:entry` (admins). Clients can emit `scan` and `scan:stop` (tasks.run) and `activity:start`, `activity:heartbeat`, `activity:stop`. Sources: `docs.romm.app/latest/developers/websockets/`, `backend/endpoints/sockets/*`. |
| Socket.IO `/devices` namespace on `/ws/socket.io` | **Device-bound client token** with `devices.read`, in `auth: {token}` or a bearer header. Refused when `DEVICE_INSTALL_ENABLED=false`. | **Only** `install:queued` and `install:cancelled`. Events are not replayed, so claim on every connect (`backend/endpoints/sockets/devices.py:105`). |
| `/netplay/socket.io` | Session | EmulatorJS netplay rooms (not relevant to a native client) |
| Notification channels (webhook, email, Apprise) | Per user, `me.write` | `POST`s RomM notifications (scan or task completed or failed, install done, role changed, custom) to a URL, signed with `X-RomM-Signature: sha256=` when a secret is set (`docs/BACKEND_ARCHITECTURE.md` §7.10). **No save, snapshot or library-item events.** |
| `POST /api/notifications {title, body, icon, link}` | me.write | A client can push its own notification, for example `kind: "myapp.sync_done"`, to the user's other sessions |
| Tasks API | tasks.run (admin) | `GET /tasks`, `/tasks/status`, `/tasks/{id}` (scan progress in `meta.scan_stats`), `POST /tasks/scan`, `POST /tasks/run/{name}` |
| Audit log `GET /audit-events?since=&action=&target_type=&max_id=` | me.read (own events; everyone's for admins with users.read) | `rom.delete`, `rom.edit`, `platform.delete`, `collection.*` and more. An admin client could use it as a deletion or change feed. It does **not** record save or state activity (`backend/models/audit_event.py`). |

**Net result:** there is **no push channel for "a save, state or snapshot changed on another device"** and no general "library changed" event for token-authenticated clients. A native client can open the default namespace only if it holds a session cookie (from `POST /api/login` with Basic credentials). That gets it `scan:done` (to trigger a library delta refresh), `sync:conflict` and `activity:*`. Otherwise it polls.

---

## 8. RetroAchievements, stats, misc

- **RA:** the user sets `ra_username` through `PUT /users/{id}`. `POST /users/{id}/ra/refresh {incremental}` queues a progression sync and `ra:synced` reports when it ends. `GET /users/me` returns `ra_progression {total, results:[{rom_ra_id, max_possible, num_awarded, num_awarded_hardcore, most_recent_awarded_date, highest_award_kind, earned_achievements:[{ra_id, date, date_hardcore}]}]}` (`backend/handler/metadata/ra_handler.py:82-102`). ROMs carry `ra_id`, `ra_hash` (per platform, computed by `rahasher`) and `merged_ra_metadata` (achievement list with badges). The **server does not proxy RA login or runtime**: the emulator (rcheevos) must log in to RA itself, and RomM stores no RA password or token for the client. The `has_ra` filter exists, and a scheduled task syncs progress.
- **Stats:** `GET /stats?include_platform_stats=` (roms.read) returns `{PLATFORMS, ROMS, SAVES, STATES, SCREENSHOTS, TOTAL_FILESIZE_BYTES, METADATA_COVERAGE?, REGION_BREAKDOWN?}`, counting only what the caller can see (`backend/endpoints/stats.py`).
- **Exports** (platforms.write): `POST /export/gamelist-xml` and `POST /export/pegasus` write ES-DE and Pegasus metadata files on the server.
- **Server-side emulator streaming** (`/streaming/*`) and the **Jukebox** (`/music/*`) exist and are out of scope here.
- **Per-user free-form settings:** `User.ui_settings` (a JSON dict) is **replaced whole** by `PUT /users/{id}` (multipart field `ui_settings`, `backend/endpoints/user.py:580-597`). It is shared with the web UI and has no concurrency check.

---

## 9. Limits: rate limits, CORS, sizes

| Limit | Value | Source |
|---|---|---|
| General API rate limit | **None** | `enforce_rate_limit` is used only in the places listed below |
| Device auth init | 10 per minute per IP | `backend/utils/device_auth.py:30-33` |
| Device token poll | 60 per minute per IP, plus `slow_down` when polling faster than `interval` (5 s) | same |
| Pair-code exchange | 5 per minute per IP | `backend/utils/client_tokens.py:24-25` |
| Metadata heartbeat | 20 per minute per IP | `backend/endpoints/heartbeat.py:89` |
| Failed logins | Logged, no lockout (log line meant for fail2ban) | `backend/endpoints/auth.py:94-113` |
| Asset upload size | `MAX_ASSET_UPLOAD_SIZE_BYTES` = **512 MiB** for `/saves`, `/states`, `/screenshots`, `/snapshots`, `/sync/retroarch`; memory cards 256 MiB; checked by `Content-Length` middleware (400/413) | `backend/main.py:142-164`, `backend/config/__init__.py:490` |
| Save and state uploads | **Single multipart request. No chunked or resumable upload.** ROM uploads only are chunked. | `backend/endpoints/roms/upload.py` |
| Page size | `limit` ≤ 10,000 (audit ≤ 200, music ≤ 1,000, snapshot history ≤ 100) | `backend/endpoints/responses/base.py:30` |
| ID lists | `rom_ids` ≤ 500 | `backend/utils/validation.py:25` |
| Play-session batch | ≤ 100 | `backend/endpoints/play_sessions.py:28` |
| CORS | `ROMM_CORS_ALLOWED_ORIGINS` (empty by default, so no cross-origin). Irrelevant to native apps, which send no `Origin`. | `backend/main.py:130-136` |
| Download auth | `DISABLE_DOWNLOAD_ENDPOINT_AUTH=true` opens ROM, firmware and feed downloads (some setups enable it for Tinfoil) | `backend/config/__init__.py:215` |

---

## 10. Gaps a sync-heavy client must fill itself

**Library refresh**

1. **No unified change feed or cursor.** `updated_after` exists on platforms, ROMs and regular and smart collections, but deletions and hides need a diff against `/identifiers`. Firmware, saves and states have **no** `updated_after`. Plan per-entity watermarks and use **server-time** watermarks: take the max `updated_at` you received, not your local clock.
2. **Per-user ROM data does not bump `Rom.updated_at`.** Changes to rating, status, `last_played`, backlog or hidden made on another device are invisible to `GET /roms?updated_after=`. They must be refetched, for example with `order_by=last_played`, or by periodically hydrating `rom_user` via `rom_ids=` batches of 500.
3. **Rescans bump `updated_at` broadly.** Expect large deltas after an update or complete scan, and avoid re-downloading cover images unless the `?ts=` part or the path changed.
4. **Offset paging is unstable while the library changes.** Use the `rom_id_index` snapshot plus `rom_ids=` hydration.
5. **No ETag or 304 on JSON.** Cache responses yourself. Static resources do carry HTTP cache headers.
6. **Push:** a token-only client gets no library or save events. It needs a session cookie for the `/ws` default namespace, or it must poll. `scan:done` is the best "refresh now" trigger.

**Saves and states**

7. **Two save APIs coexist.** Generation 1 (slots plus negotiate) is on every 5.x server. Generation 2 (channels plus snapshots) is 5.5 beta only. The client needs both code paths and a capability switch (`heartbeat.SAVE_SYNC`).
8. **States have no history, slots or conflict detection before 5.5.** On 5.4 the client must compare `content_hash` and `updated_at` from `GET /states` itself and decide what wins. Re-uploading by the same file name overwrites the state.
9. **Negotiate covers only saves.** On 5.4 there is no server-side negotiate for states or screenshots.
10. **No conflict resolution.** The server reports `conflict` (generation 1), or stores a `branch` and answers 409 (generation 2). UI and policy (keep both, pick newest, archive to a `null` slot) are up to the client.
11. **Channel discovery is per ROM file.** `GET /channels` needs `rom_file_id`s (or a `channel_id`, or `detached_platform_id`). There is no "all my channels changed since X". Batch the installed ROMs' file IDs and compare `current_snapshot_id` or `digest` against the local `held` record.
12. **The client must compute the server's hash scheme exactly:** MD5 of the bytes, or for a zip, MD5 over sorted `name:md5` lines joined by `\n`. The 5.5 `identity_hash`, which strips the RTC member, is computed server-side. The client still sends the plain content hash in manifests.
13. **Emulator and core naming is a free-form string** (≤50 characters, must also be a valid folder name). The client must use consistent names (`emulator`, `core`, `cores[]`) across its own devices or pairing breaks. RetroArch WebDAV maps core folder names through `sync.retroarch.emulator_names`.
14. **Mapping local save files to `(rom_id, slot)` or `rom_file_id` is the client's job.** Use `GET /roms/by-hash`, and the ROM's `save_target` and `title_id` fields where sigil filled them. The server's sigil library is `rommapp/argosy-sigil` (C/C++ with Python bindings; `docker/Dockerfile:134-153`) and may be reusable over FFI.
15. **Timestamps:** negotiate needs a trustworthy client `updated_at`. Device clocks drift, and a baseline hash beats a timestamp. Always send `content_hash`.
16. **Uploads are not resumable** (single multipart up to 512 MiB). Large PS2 or Switch saves and states need retry logic. Idempotency comes from hash dedup: a retried slotted upload is promoted, not duplicated.
17. **Screenshots** have no hash and no list endpoint, and gallery uploads overwrite by file name. Deduplicate by file name or local hash.
18. **No total playtime per ROM.** Sum `/play-sessions` yourself. Generate a stable `start_time` per session so retries deduplicate.
19. **No server-side settings or config sync for the frontend** (emulator configs, controller maps, shaders). Options are `ui_settings` (whole-blob replace, shared with the web UI) or WebDAV `config/` blobs. Both are workarounds.
20. **No per-user offline "intent queue"** (for example "favorite toggled while offline"). Last write wins everywhere outside saves and snapshots.
21. **Refresh tokens rotate and are single use.** Concurrent refreshes from two threads log the client out. Serialize refresh, or prefer the long-lived device-bound client token from the device flow.
22. **Docs and code disagree** (login route, pair-code TTL). Trust `/openapi.json` from the target server and generate Rust types from it (for example with `progenitor` or `openapi-generator`), per version.

---

## 11. Suggested client mapping (short)

- **Onboarding:** `GET /heartbeat` → device flow (`/auth/device/init`, show a QR of `server + verification_path_complete`, poll `/auth/device/token`) → store the `rmm_…` token and `device_id` in the OS keystore. Fallback: a user-created token plus `/client-tokens/exchange`.
- **Library:** initial `GET /platforms`, then `GET /roms?with_rom_id_index=true&with_provider_metadata=false&limit=1` to get the ID list, then hydrate in `rom_ids` batches of 500. Delta: `updated_after=<server max updated_at>` on platforms, ROMs and collections, plus `/identifiers` diffs for removals. Refresh `rom_user` separately. Watch `scan:done` if a session socket is available.
- **Saves:** on 5.4, negotiate → download (`optimistic=false`, then `/downloaded` with a hash) or upload (`slot=autosave&device_id&content_hash&overwrite=false`) → `/sync/sessions/{id}/complete` with play sessions. On 5.5, per channel, `GET /channels?rom_file_id=…&device_id=` → push snapshots with `expected_current_id` → handle 400 `missing` and 409 `branch` → `GET /snapshots/{id}?hold=true` after applying a pull.
- **States:** 5.5 snapshot `states` bank; 5.4 `/states` with client-side comparison.
- **Presence and playtime:** `POST /activity/heartbeat` every ~60 s while playing; batch `POST /play-sessions` on exit (retry-safe).

---

## Appendix A: every route in the analysed commit

Generated by AST-parsing every `protected_route(...)` and bare `@router.*` decorator under `backend/endpoints/` (sub-router prefixes are filled in). "open if DISABLE_DOWNLOAD_ENDPOINT_AUTH" means the route drops its scope requirement when that environment flag is on. "public (self-checked)" routes take no credential, or check their caller themselves.

| Method | Path (under /api) | Scopes | Handler | Source |
|---|---|---|---|---|
| GET | `/activity` | roms.user.read | `get_all_activity` | `backend/endpoints/activity.py:47` |
| DELETE | `/activity/heartbeat` | roms.user.write | `clear_device_activity` | `backend/endpoints/activity.py:123` |
| POST | `/activity/heartbeat` | roms.user.write | `device_heartbeat` | `backend/endpoints/activity.py:76` |
| GET | `/activity/rom/{rom_id}` | roms.user.read | `get_rom_activity` | `backend/endpoints/activity.py:54` |
| GET | `/audit-events` | me.read | `get_audit_events` | `backend/endpoints/audit_events.py:36` |
| POST | `/auth/device/approve` | me.write | `approve` | `backend/endpoints/device/auth.py:199` |
| POST | `/auth/device/deny` | me.write | `deny` | `backend/endpoints/device/auth.py:335` |
| POST | `/auth/device/init` | public (self-checked) | `device_auth_init` | `backend/endpoints/device/auth.py:80` |
| GET | `/auth/device/pending/{user_code}` | me.read | `get_pending` | `backend/endpoints/device/auth.py:134` |
| POST | `/auth/device/token` | public (self-checked) | `token` | `backend/endpoints/device/auth.py:381` |
| GET | `/channels` | assets.read | `get_channels` | `backend/endpoints/channels.py:70` |
| POST | `/channels` | assets.write | `create_channel` | `backend/endpoints/channels.py:129` |
| DELETE | `/channels/{id}` | assets.write | `delete_channel` | `backend/endpoints/channels.py:260` |
| PATCH | `/channels/{id}` | assets.write | `update_channel` | `backend/endpoints/channels.py:154` |
| POST | `/channels/{id}/attach` | assets.write | `attach_channel` | `backend/endpoints/channels.py:183` |
| DELETE | `/channels/{id}/held` | assets.read | `clear_held` | `backend/endpoints/channels.py:232` |
| GET | `/client-tokens` | me.read | `list_tokens` | `backend/endpoints/client_tokens.py:110` |
| POST | `/client-tokens` | me.write | `create_token` | `backend/endpoints/client_tokens.py:73` |
| GET | `/client-tokens/all` | users.read | `list_all_tokens` | `backend/endpoints/client_tokens.py:295` |
| POST | `/client-tokens/exchange` | public (self-checked) | `exchange_pair_code` | `backend/endpoints/client_tokens.py:284` |
| GET | `/client-tokens/pair/{code}/status` | public (self-checked) | `pair_status` | `backend/endpoints/client_tokens.py:257` |
| DELETE | `/client-tokens/{token_id}` | no scope listed (route checks the caller itself) | `delete_token` | `backend/endpoints/client_tokens.py:135` |
| DELETE | `/client-tokens/{token_id}/admin` | users.write | `admin_delete_token` | `backend/endpoints/client_tokens.py:312` |
| POST | `/client-tokens/{token_id}/pair` | me.write | `pair_token` | `backend/endpoints/client_tokens.py:222` |
| PUT | `/client-tokens/{token_id}/regenerate` | me.write | `regenerate_token` | `backend/endpoints/client_tokens.py:175` |
| GET | `/collections` | collections.read | `get_collections` | `backend/endpoints/collections.py:343` |
| POST | `/collections` | collections.write | `add_collection` | `backend/endpoints/collections.py:211` |
| GET | `/collections/identifiers` | collections.read | `get_collection_identifiers` | `backend/endpoints/collections.py:362` |
| GET | `/collections/smart` | collections.read | `get_smart_collections` | `backend/endpoints/collections.py:421` |
| POST | `/collections/smart` | collections.write | `add_smart_collection` | `backend/endpoints/collections.py:294` |
| GET | `/collections/smart/identifiers` | collections.read | `get_smart_collection_identifiers` | `backend/endpoints/collections.py:442` |
| DELETE | `/collections/smart/{id}` | collections.write | `delete_smart_collection` | `backend/endpoints/collections.py:914` |
| GET | `/collections/smart/{id}` | collections.read | `get_smart_collection` | `backend/endpoints/collections.py:500` |
| PUT | `/collections/smart/{id}` | collections.write | `update_smart_collection` | `backend/endpoints/collections.py:782` |
| PUT | `/collections/smart/{id}/visibility` | collections.write | `update_smart_collection_visibility` | `backend/endpoints/collections.py:857` |
| GET | `/collections/virtual` | collections.read | `get_virtual_collections` | `backend/endpoints/collections.py:373` |
| GET | `/collections/virtual/identifiers` | collections.read | `get_virtual_collection_identifiers` | `backend/endpoints/collections.py:406` |
| GET | `/collections/virtual/{id}` | collections.read | `get_virtual_collection` | `backend/endpoints/collections.py:478` |
| DELETE | `/collections/{id}` | collections.write | `delete_collection` | `backend/endpoints/collections.py:885` |
| GET | `/collections/{id}` | collections.read | `get_collection` | `backend/endpoints/collections.py:458` |
| PUT | `/collections/{id}` | collections.write | `update_collection` | `backend/endpoints/collections.py:525` |
| DELETE | `/collections/{id}/roms` | collections.write | `remove_roms_from_collection` | `backend/endpoints/collections.py:743` |
| POST | `/collections/{id}/roms` | collections.write | `add_roms_to_collection` | `backend/endpoints/collections.py:709` |
| PUT | `/collections/{id}/visibility` | collections.write | `update_collection_visibility` | `backend/endpoints/collections.py:674` |
| GET | `/config` | public (self-checked) | `get_config` | `backend/endpoints/configs.py:163` |
| PUT | `/config/converto_settings` | platforms.write | `update_converto_settings` | `backend/endpoints/configs.py:436` |
| POST | `/config/exclude` | platforms.write | `add_exclusion` | `backend/endpoints/configs.py:345` |
| DELETE | `/config/exclude/{exclusion_type}/{exclusion_value}` | platforms.write | `delete_exclusion` | `backend/endpoints/configs.py:368` |
| PUT | `/config/scan` | platforms.write | `update_scan_settings` | `backend/endpoints/configs.py:393` |
| POST | `/config/system/platforms` | platforms.write | `add_platform_binding` | `backend/endpoints/configs.py:247` |
| DELETE | `/config/system/platforms/{fs_slug}` | platforms.write | `delete_platform_binding` | `backend/endpoints/configs.py:272` |
| POST | `/config/system/versions` | platforms.write | `add_platform_version` | `backend/endpoints/configs.py:296` |
| DELETE | `/config/system/versions/{fs_slug}` | platforms.write | `delete_platform_version` | `backend/endpoints/configs.py:321` |
| GET | `/devices` | devices.read | `get_devices` | `backend/endpoints/device/__init__.py:189` |
| POST | `/devices` | devices.write | `register_device` | `backend/endpoints/device/__init__.py:98` |
| GET | `/devices/online` | devices.read | `get_online_devices` | `backend/endpoints/device/install.py:150` |
| DELETE | `/devices/{device_id}` | devices.write | `delete_device` | `backend/endpoints/device/__init__.py:255` |
| GET | `/devices/{device_id}` | devices.read | `get_device` | `backend/endpoints/device/__init__.py:209` |
| PUT | `/devices/{device_id}` | devices.write | `update_device` | `backend/endpoints/device/__init__.py:225` |
| GET | `/devices/{device_id}/installs` | devices.read | `list_install_requests` | `backend/endpoints/device/install.py:265` |
| POST | `/devices/{device_id}/installs` | devices.write, roms.read | `create_install_request` | `backend/endpoints/device/install.py:190` |
| POST | `/devices/{device_id}/installs/claim` | devices.write, roms.read | `claim_install_requests` | `backend/endpoints/device/install.py:300` |
| DELETE | `/devices/{device_id}/installs/{request_id}` | devices.write | `cancel_install_request` | `backend/endpoints/device/install.py:385` |
| PUT | `/devices/{device_id}/installs/{request_id}` | devices.write | `update_install_request` | `backend/endpoints/device/install.py:346` |
| POST | `/export/gamelist-xml` | platforms.write | `export_gamelist_xml` | `backend/endpoints/export.py:48` |
| POST | `/export/pegasus` | platforms.write | `export_pegasus` | `backend/endpoints/export.py:109` |
| GET | `/feeds/fpkgi/{platform_slug}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `fpkgi_feed` | `backend/endpoints/feeds.py:603` |
| GET | `/feeds/kekatsu/{platform_slug}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `kekatsu_ds_feed` | `backend/endpoints/feeds.py:677` |
| GET | `/feeds/pkgi/ps3/{content_type}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgi_ps3_feed` | `backend/endpoints/feeds.py:315` |
| GET | `/feeds/pkgi/psp/{content_type}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgi_psp_feed` | `backend/endpoints/feeds.py:458` |
| GET | `/feeds/pkgi/psvita/{content_type}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgi_psvita_feed` | `backend/endpoints/feeds.py:387` |
| GET | `/feeds/pkgj/psp/dlc` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgj_psp_dlcs_feed` | `backend/endpoints/feeds.py:819` |
| GET | `/feeds/pkgj/psp/games` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgj_psp_games_feed` | `backend/endpoints/feeds.py:749` |
| GET | `/feeds/pkgj/psvita/dlc` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgj_psv_dlcs_feed` | `backend/endpoints/feeds.py:958` |
| GET | `/feeds/pkgj/psvita/games` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgj_psv_games_feed` | `backend/endpoints/feeds.py:887` |
| GET | `/feeds/pkgj/psx/games` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `pkgj_psx_games_feed` | `backend/endpoints/feeds.py:1023` |
| GET | `/feeds/tinfoil` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `tinfoil_index_feed` | `backend/endpoints/feeds.py:168` |
| GET | `/feeds/webrcade` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `platforms_webrcade_feed` | `backend/endpoints/feeds.py:98` |
| GET | `/firmware` | firmware.read | `get_platform_firmware` | `backend/endpoints/firmware.py:162` |
| POST | `/firmware` | firmware.write | `add_firmware` | `backend/endpoints/firmware.py:67` |
| POST | `/firmware/delete` | firmware.write | `delete_firmware` | `backend/endpoints/firmware.py:288` |
| GET | `/firmware/identifiers` | firmware.read | `get_firmware_identifiers` | `backend/endpoints/firmware.py:183` |
| GET | `/firmware/{id}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) firmware.read | `get_firmware` | `backend/endpoints/firmware.py:203` |
| GET | `/firmware/{id}/content/{file_name}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) firmware.read | `get_firmware_content` | `backend/endpoints/firmware.py:266` |
| HEAD | `/firmware/{id}/content/{file_name}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) firmware.read | `head_firmware_content` | `backend/endpoints/firmware.py:244` |
| POST | `/forgot-password` | public (self-checked) | `request_password_reset` | `backend/endpoints/auth.py:478` |
| GET | `/heartbeat` | public (self-checked) | `heartbeat` | `backend/endpoints/heartbeat.py:107` |
| GET | `/heartbeat/metadata/{source}` | public (self-checked) | `metadata_heartbeat` | `backend/endpoints/heartbeat.py:243` |
| POST | `/login` | public (self-checked) | `login` | `backend/endpoints/auth.py:166` |
| GET | `/login/openid` | public (self-checked) | `login_via_openid` | `backend/endpoints/auth.py:376` |
| POST | `/logout` | public (self-checked) | `logout` | `backend/endpoints/auth.py:195` |
| GET | `/logs` | logs.read | `get_logs` | `backend/endpoints/logs.py:29` |
| GET | `/memory-cards` | assets.read | `get_memory_cards` | `backend/endpoints/memory_cards.py:159` |
| POST | `/memory-cards` | assets.write | `add_memory_card` | `backend/endpoints/memory_cards.py:113` |
| POST | `/memory-cards/delete` | assets.write | `delete_memory_cards` | `backend/endpoints/memory_cards.py:479` |
| GET | `/memory-cards/shared` | assets.read | `get_shared_memory_cards` | `backend/endpoints/memory_cards.py:171` |
| GET | `/memory-cards/versions/{id}/content` | assets.read | `download_memory_card_version` | `backend/endpoints/memory_cards.py:243` |
| GET | `/memory-cards/{id}` | assets.read | `get_memory_card` | `backend/endpoints/memory_cards.py:357` |
| PUT | `/memory-cards/{id}` | assets.write | `rename_memory_card` | `backend/endpoints/memory_cards.py:418` |
| GET | `/memory-cards/{id}/content` | assets.read | `download_memory_card` | `backend/endpoints/memory_cards.py:270` |
| GET | `/memory-cards/{id}/versions` | assets.read | `get_memory_card_versions` | `backend/endpoints/memory_cards.py:391` |
| POST | `/memory-cards/{id}/versions` | assets.write | `upload_memory_card_version` | `backend/endpoints/memory_cards.py:309` |
| PUT | `/memory-cards/{id}/visibility` | assets.write | `update_memory_card_visibility` | `backend/endpoints/memory_cards.py:450` |
| GET | `/music/albums` | roms.read | `get_music_albums` | `backend/endpoints/music.py:305` |
| GET | `/music/artists` | roms.read | `get_music_artists` | `backend/endpoints/music.py:273` |
| DELETE | `/music/favorites` | playlists.write | `remove_music_favorites` | `backend/endpoints/music.py:176` |
| GET | `/music/favorites` | playlists.read | `get_music_favorites` | `backend/endpoints/music.py:145` |
| POST | `/music/favorites` | playlists.write | `add_music_favorites` | `backend/endpoints/music.py:160` |
| GET | `/music/game-genres` | roms.read | `get_music_game_genres` | `backend/endpoints/music.py:401` |
| GET | `/music/games` | roms.read | `get_music_games` | `backend/endpoints/music.py:486` |
| GET | `/music/genres` | roms.read | `get_music_genres` | `backend/endpoints/music.py:337` |
| GET | `/music/platforms` | roms.read | `get_music_platforms` | `backend/endpoints/music.py:446` |
| GET | `/music/playlists` | playlists.read | `get_playlists` | `backend/endpoints/music_playlists.py:81` |
| POST | `/music/playlists` | playlists.write | `add_playlist` | `backend/endpoints/music_playlists.py:100` |
| DELETE | `/music/playlists/{id}` | playlists.write | `delete_playlist` | `backend/endpoints/music_playlists.py:190` |
| GET | `/music/playlists/{id}` | playlists.read | `get_playlist` | `backend/endpoints/music_playlists.py:128` |
| PUT | `/music/playlists/{id}` | playlists.write | `update_playlist` | `backend/endpoints/music_playlists.py:152` |
| DELETE | `/music/playlists/{id}/tracks` | playlists.write | `remove_playlist_tracks` | `backend/endpoints/music_playlists.py:269` |
| GET | `/music/playlists/{id}/tracks` | playlists.read | `get_playlist_tracks` | `backend/endpoints/music_playlists.py:208` |
| POST | `/music/playlists/{id}/tracks` | playlists.write | `add_playlist_tracks` | `backend/endpoints/music_playlists.py:246` |
| PUT | `/music/playlists/{id}/tracks/order` | playlists.write | `set_playlist_track_order` | `backend/endpoints/music_playlists.py:296` |
| GET | `/music/stats` | roms.read | `get_music_stats` | `backend/endpoints/music.py:530` |
| GET | `/music/tracks` | roms.read | `get_music_tracks` | `backend/endpoints/music.py:132` |
| GET | `/music/years` | roms.read | `get_music_years` | `backend/endpoints/music.py:369` |
| GET | `/netplay/list` | roms.read | `get_rooms` | `backend/endpoints/netplay.py:65` |
| GET | `/notification-channels` | me.read | `get_notification_channels` | `backend/endpoints/notification_channels.py:66` |
| POST | `/notification-channels` | me.write | `create_notification_channel` | `backend/endpoints/notification_channels.py:145` |
| GET | `/notification-channels/apprise-services` | me.read | `get_apprise_services` | `backend/endpoints/notification_channels.py:82` |
| POST | `/notification-channels/apprise-services/parse` | me.read | `parse_apprise_url` | `backend/endpoints/notification_channels.py:102` |
| DELETE | `/notification-channels/{channel_id}` | me.write | `delete_notification_channel` | `backend/endpoints/notification_channels.py:230` |
| PATCH | `/notification-channels/{channel_id}` | me.write | `update_notification_channel` | `backend/endpoints/notification_channels.py:189` |
| POST | `/notification-channels/{channel_id}/confirm` | me.write | `confirm_notification_channel` | `backend/endpoints/notification_channels.py:282` |
| POST | `/notification-channels/{channel_id}/resend-code` | me.write | `resend_notification_channel_code` | `backend/endpoints/notification_channels.py:324` |
| POST | `/notification-channels/{channel_id}/test` | me.write | `test_notification_channel` | `backend/endpoints/notification_channels.py:252` |
| DELETE | `/notifications` | me.write | `dismiss_all_notifications` | `backend/endpoints/notifications.py:131` |
| GET | `/notifications` | me.read | `get_notifications` | `backend/endpoints/notifications.py:29` |
| POST | `/notifications` | me.write | `create_notification` | `backend/endpoints/notifications.py:54` |
| POST | `/notifications/read` | me.write | `mark_notifications_read` | `backend/endpoints/notifications.py:92` |
| DELETE | `/notifications/{notification_id}` | me.write | `dismiss_notification` | `backend/endpoints/notifications.py:112` |
| GET | `/oauth/openid` | public (self-checked) | `auth_openid` | `backend/endpoints/auth.py:424` |
| GET | `/permissions/catalog` | users.read | `get_permission_catalog` | `backend/endpoints/permissions.py:103` |
| GET | `/permissions/groups` | users.read | `list_permission_groups` | `backend/endpoints/permissions.py:176` |
| POST | `/permissions/groups` | users.write | `create_permission_group` | `backend/endpoints/permissions.py:194` |
| DELETE | `/permissions/groups/{id}` | users.write | `delete_permission_group` | `backend/endpoints/permissions.py:310` |
| PUT | `/permissions/groups/{id}` | users.write | `update_permission_group` | `backend/endpoints/permissions.py:241` |
| DELETE | `/permissions/hidden` | users.write | `remove_hidden_entity` | `backend/endpoints/permissions.py:512` |
| POST | `/permissions/hidden` | users.write | `add_hidden_entity` | `backend/endpoints/permissions.py:462` |
| GET | `/permissions/me` | me.read | `get_my_permissions` | `backend/endpoints/permissions.py:88` |
| GET | `/permissions/users/{user_id}` | users.read | `get_user_permissions` | `backend/endpoints/permissions.py:374` |
| PUT | `/permissions/users/{user_id}` | users.write | `update_user_permissions` | `backend/endpoints/permissions.py:397` |
| GET | `/platforms` | platforms.read | `get_platforms` | `backend/endpoints/platform.py:70` |
| POST | `/platforms` | platforms.write | `add_platform` | `backend/endpoints/platform.py:47` |
| GET | `/platforms/filesystem` | platforms.read | `get_filesystem_platforms_endpoint` | `backend/endpoints/platform.py:110` |
| GET | `/platforms/identifiers` | platforms.read | `get_platform_identifiers` | `backend/endpoints/platform.py:91` |
| GET | `/platforms/supported` | platforms.read | `get_supported_platforms_endpoint` | `backend/endpoints/platform.py:103` |
| DELETE | `/platforms/{id}` | platforms.write | `delete_platform` | `backend/endpoints/platform.py:215` |
| GET | `/platforms/{id}` | platforms.read | `get_platform` | `backend/endpoints/platform.py:126` |
| PUT | `/platforms/{id}` | platforms.write | `update_platform` | `backend/endpoints/platform.py:149` |
| GET | `/play-sessions` | roms.user.read | `get_play_sessions` | `backend/endpoints/play_sessions.py:136` |
| POST | `/play-sessions` | roms.user.write | `ingest_play_sessions` | `backend/endpoints/play_sessions.py:75` |
| DELETE | `/play-sessions/{session_id}` | roms.user.write | `delete_play_session` | `backend/endpoints/play_sessions.py:191` |
| GET | `/recommendations` | roms.read | `get_recommendations` | `backend/endpoints/recommendations.py:23` |
| POST | `/reset-password` | public (self-checked) | `reset_password` | `backend/endpoints/auth.py:514` |
| GET | `/roms` | roms.read | `get_roms` | `backend/endpoints/roms/__init__.py:632` |
| GET | `/roms/by-hash` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_rom_by_hash` | `backend/endpoints/roms/__init__.py:1323` |
| GET | `/roms/by-metadata-provider` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_rom_by_metadata_provider` | `backend/endpoints/roms/__init__.py:1249` |
| POST | `/roms/delete` | roms.write | `delete_roms` | `backend/endpoints/roms/__init__.py:2549` |
| GET | `/roms/download` | roms.read | `download_roms` | `backend/endpoints/roms/__init__.py:1072` |
| GET | `/roms/filter-values` | roms.read | `get_gallery_filter_values` | `backend/endpoints/roms/__init__.py:1361` |
| GET | `/roms/filters` | roms.read | `get_rom_filters` | `backend/endpoints/roms/__init__.py:1353` |
| GET | `/roms/identifiers` | roms.read | `get_rom_identifiers` | `backend/endpoints/roms/__init__.py:958` |
| POST | `/roms/physical` | roms.write | `create_physical_rom` | `backend/endpoints/roms/__init__.py:1898` |
| GET | `/roms/random` | roms.read | `get_random_rom` | `backend/endpoints/roms/__init__.py:970` |
| POST | `/roms/upload/start` | roms.write | `start_chunked_upload` | `backend/endpoints/roms/upload.py:345` |
| PUT | `/roms/upload/{upload_id}` | roms.write | `upload_chunk` | `backend/endpoints/roms/upload.py:484` |
| POST | `/roms/upload/{upload_id}/cancel` | roms.write | `cancel_chunked_upload` | `backend/endpoints/roms/upload.py:692` |
| POST | `/roms/upload/{upload_id}/complete` | roms.write | `complete_chunked_upload` | `backend/endpoints/roms/upload.py:636` |
| GET | `/roms/{file_id}/files` | roms.read | `get_romfile` | `backend/endpoints/roms/files.py:55` |
| GET | `/roms/{file_id}/files/content/{file_name}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_romfile_content` | `backend/endpoints/roms/files.py:92` |
| POST | `/roms/{file_id}/patch` | roms.read | `patch_rom` | `backend/endpoints/roms/patch.py:54` |
| GET | `/roms/{id}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_rom` | `backend/endpoints/roms/__init__.py:1455` |
| PUT | `/roms/{id}` | roms.write | `update_rom` | `backend/endpoints/roms/__init__.py:2146` |
| GET | `/roms/{id}/content/{file_name}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_rom_content` | `backend/endpoints/roms/__init__.py:1645` |
| HEAD | `/roms/{id}/content/{file_name}` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `head_rom_content` | `backend/endpoints/roms/__init__.py:1551` |
| POST | `/roms/{id}/convert-to-folder` | roms.write | `convert_rom_to_folder` | `backend/endpoints/roms/__init__.py:2518` |
| GET | `/roms/{id}/easyrpg/{path:path}` | roms.read | `get_easyrpg_file` | `backend/endpoints/roms/easyrpg.py:53` |
| PUT | `/roms/{id}/identity` | roms.write | `update_rom_identity` | `backend/endpoints/roms/__init__.py:2740` |
| GET | `/roms/{id}/installs` | devices.read, roms.read | `get_rom_installs` | `backend/endpoints/roms/installs.py:28` |
| DELETE | `/roms/{id}/manuals` | roms.write | `delete_rom_manuals` | `backend/endpoints/roms/manual.py:303` |
| POST | `/roms/{id}/manuals` | roms.write | `add_rom_manuals` | `backend/endpoints/roms/manual.py:51` |
| POST | `/roms/{id}/manuals/files` | roms.write | `add_rom_manual_file` | `backend/endpoints/roms/manual.py:209` |
| DELETE | `/roms/{id}/manuals/files/{file_id}` | roms.write | `delete_rom_manual_file` | `backend/endpoints/roms/manual.py:244` |
| POST | `/roms/{id}/manuals/redownload` | roms.write | `redownload_rom_manual` | `backend/endpoints/roms/manual.py:155` |
| GET | `/roms/{id}/notes` | roms.read | `get_rom_notes` | `backend/endpoints/roms/notes.py:31` |
| POST | `/roms/{id}/notes` | roms.user.write | `create_rom_note` | `backend/endpoints/roms/notes.py:88` |
| GET | `/roms/{id}/notes/identifiers` | roms.read | `get_rom_note_identifiers` | `backend/endpoints/roms/notes.py:65` |
| DELETE | `/roms/{id}/notes/{note_id}` | roms.user.write | `delete_rom_note` | `backend/endpoints/roms/notes.py:164` |
| PUT | `/roms/{id}/notes/{note_id}` | roms.user.write | `update_rom_note` | `backend/endpoints/roms/notes.py:122` |
| PUT | `/roms/{id}/props` | roms.user.write | `update_rom_user` | `backend/endpoints/roms/__init__.py:2675` |
| POST | `/roms/{id}/screenshots` | roms.write | `add_rom_screenshots` | `backend/endpoints/roms/screenshot.py:36` |
| DELETE | `/roms/{id}/screenshots/{file_id}` | roms.write | `delete_rom_screenshot` | `backend/endpoints/roms/screenshot.py:71` |
| GET | `/roms/{id}/similar` | roms.read | `get_similar_roms` | `backend/endpoints/roms/__init__.py:1420` |
| GET | `/roms/{id}/simple` | (open if DISABLE_DOWNLOAD_ENDPOINT_AUTH) roms.read | `get_rom_simple` | `backend/endpoints/roms/__init__.py:1399` |
| POST | `/roms/{id}/soundtracks` | roms.write | `add_rom_soundtracks` | `backend/endpoints/roms/soundtrack.py:73` |
| GET | `/roms/{id}/soundtracks/metadata` | roms.read | `get_rom_soundtrack_metadata` | `backend/endpoints/roms/soundtrack.py:36` |
| DELETE | `/roms/{id}/soundtracks/{file_id}` | roms.write | `delete_rom_soundtrack` | `backend/endpoints/roms/soundtrack.py:108` |
| POST | `/roms/{id}/walkthroughs/files` | roms.write | `add_rom_walkthrough_file` | `backend/endpoints/roms/walkthrough.py:63` |
| DELETE | `/roms/{id}/walkthroughs/files/{file_id}` | roms.write | `delete_rom_walkthrough_file` | `backend/endpoints/roms/walkthrough.py:249` |
| POST | `/roms/{id}/walkthroughs/gamefaqs` | roms.write | `add_rom_gamefaqs_walkthrough` | `backend/endpoints/roms/walkthrough.py:127` |
| DELETE | `/roms/{rom_id}/files/{file_id}` | roms.write | `delete_rom_file` | `backend/endpoints/roms/files.py:205` |
| GET | `/roms/{rom_id}/files/{file_id}/progress` | roms.read | `get_rom_file_progress` | `backend/endpoints/roms/files.py:290` |
| PUT | `/roms/{rom_id}/files/{file_id}/progress` | roms.user.write | `update_rom_file_progress` | `backend/endpoints/roms/files.py:329` |
| GET | `/saves` | assets.read | `get_saves` | `backend/endpoints/saves.py:673` |
| POST | `/saves` | assets.write | `add_save` | `backend/endpoints/saves.py:347` |
| POST | `/saves/delete` | assets.write | `delete_saves` | `backend/endpoints/saves.py:1482` |
| GET | `/saves/identifiers` | assets.read | `get_save_identifiers` | `backend/endpoints/saves.py:715` |
| GET | `/saves/layouts` | assets.read | `get_save_layouts` | `backend/endpoints/saves.py:757` |
| GET | `/saves/summary` | assets.read | `get_saves_summary` | `backend/endpoints/saves.py:723` |
| GET | `/saves/{id}` | assets.read | `get_save` | `backend/endpoints/saves.py:787` |
| PUT | `/saves/{id}` | assets.write | `update_save` | `backend/endpoints/saves.py:1257` |
| GET | `/saves/{id}/content` | assets.read | `download_save` | `backend/endpoints/saves.py:1084` |
| POST | `/saves/{id}/content` | assets.read | `merge_save_into_container` | `backend/endpoints/saves.py:1136` |
| POST | `/saves/{id}/downloaded` | devices.write | `confirm_download` | `backend/endpoints/saves.py:1203` |
| PUT | `/saves/{id}/favorite` | assets.write | `update_save_favorite` | `backend/endpoints/saves.py:1379` |
| PUT | `/saves/{id}/file-name` | assets.write | `rename_save` | `backend/endpoints/saves.py:1448` |
| PUT | `/saves/{id}/labels` | assets.write | `update_save_labels` | `backend/endpoints/saves.py:1403` |
| POST | `/saves/{id}/track` | devices.write | `track_save` | `backend/endpoints/saves.py:1529` |
| POST | `/saves/{id}/untrack` | devices.write | `untrack_save` | `backend/endpoints/saves.py:1555` |
| PUT | `/saves/{id}/visibility` | assets.write | `update_save_visibility` | `backend/endpoints/saves.py:1342` |
| POST | `/screenshots` | assets.write | `add_screenshot` | `backend/endpoints/screenshots.py:57` |
| DELETE | `/screenshots/{id}` | assets.write | `delete_screenshot` | `backend/endpoints/screenshots.py:223` |
| PUT | `/screenshots/{id}` | assets.write | `update_screenshot` | `backend/endpoints/screenshots.py:196` |
| GET | `/screenshots/{id}/content` | assets.read | `download_screenshot` | `backend/endpoints/screenshots.py:150` |
| GET | `/search/cover` | roms.read | `search_cover` | `backend/endpoints/search.py:370` |
| GET | `/search/roms` | roms.read | `search_rom` | `backend/endpoints/search.py:106` |
| GET | `/setup/library` | no scope listed (route checks the caller itself) | `get_setup_library_info` | `backend/endpoints/heartbeat.py:339` |
| POST | `/setup/platforms` | no scope listed (route checks the caller itself) | `create_setup_platforms` | `backend/endpoints/heartbeat.py:446` |
| GET | `/snapshots` | assets.read | `get_snapshots` | `backend/endpoints/snapshots.py:337` |
| POST | `/snapshots` | assets.write | `push_snapshot` | `backend/endpoints/snapshots.py:634` |
| GET | `/snapshots/{id}` | assets.read | `get_snapshot` | `backend/endpoints/snapshots.py:414` |
| PATCH | `/snapshots/{id}` | assets.write | `update_snapshot` | `backend/endpoints/snapshots.py:747` |
| GET | `/states` | assets.read | `get_states` | `backend/endpoints/states.py:218` |
| POST | `/states` | assets.write | `add_state` | `backend/endpoints/states.py:111` |
| POST | `/states/delete` | assets.write | `delete_states` | `backend/endpoints/states.py:545` |
| GET | `/states/identifiers` | assets.read | `get_state_identifiers` | `backend/endpoints/states.py:245` |
| GET | `/states/{id}` | assets.read | `get_state` | `backend/endpoints/states.py:260` |
| PUT | `/states/{id}` | assets.write | `update_state` | `backend/endpoints/states.py:330` |
| GET | `/states/{id}/content` | assets.read | `download_state` | `backend/endpoints/states.py:282` |
| PUT | `/states/{id}/favorite` | assets.write | `update_state_favorite` | `backend/endpoints/states.py:443` |
| PUT | `/states/{id}/file-name` | assets.write | `rename_state` | `backend/endpoints/states.py:512` |
| PUT | `/states/{id}/labels` | assets.write | `update_state_labels` | `backend/endpoints/states.py:467` |
| PUT | `/states/{id}/visibility` | assets.write | `update_state_visibility` | `backend/endpoints/states.py:406` |
| GET | `/stats` | roms.read | `stats` | `backend/endpoints/stats.py:19` |
| GET | `/streaming/config` | roms.read | `get_config` | `backend/endpoints/streaming.py:381` |
| GET | `/streaming/containers` | roms.read | `list_containers` | `backend/endpoints/streaming.py:1818` |
| POST | `/streaming/desktop` | roms.user.write | `claim_desktop_session` | `backend/endpoints/streaming.py:1891` |
| DELETE | `/streaming/sessions` | roms.user.write | `force_release_all` | `backend/endpoints/streaming.py:2074` |
| GET | `/streaming/sessions` | roms.read | `list_sessions` | `backend/endpoints/streaming.py:2034` |
| POST | `/streaming/sessions` | roms.user.write | `claim_session` | `backend/endpoints/streaming.py:922` |
| GET | `/streaming/sessions/joinable` | roms.read | `list_joinable_sessions` | `backend/endpoints/streaming.py:1980` |
| DELETE | `/streaming/sessions/{platform}` | roms.user.write | `release_session` | `backend/endpoints/streaming.py:1760` |
| POST | `/streaming/sessions/{platform}/heartbeat` | roms.user.write | `heartbeat_session` | `backend/endpoints/streaming.py:1357` |
| POST | `/streaming/sessions/{platform}/join` | roms.read | `join_session` | `backend/endpoints/streaming.py:1456` |
| POST | `/streaming/sessions/{platform}/load-state` | roms.user.write | `load_state` | `backend/endpoints/streaming.py:1667` |
| POST | `/streaming/sessions/{platform}/mute` | roms.user.write | `set_mute` | `backend/endpoints/streaming.py:1583` |
| POST | `/streaming/sessions/{platform}/save-and-exit` | roms.user.write | `save_and_exit_session` | `backend/endpoints/streaming.py:1231` |
| POST | `/streaming/sessions/{platform}/save-state` | roms.user.write | `save_state` | `backend/endpoints/streaming.py:1615` |
| GET | `/streaming/sessions/{platform}/status` | roms.read | `session_status` | `backend/endpoints/streaming.py:1422` |
| POST | `/streaming/sessions/{platform}/swap-disc` | roms.user.write | `swap_disc` | `backend/endpoints/streaming.py:1708` |
| POST | `/streaming/sessions/{platform}/volume` | roms.user.write | `set_volume` | `backend/endpoints/streaming.py:1551` |
| GET | `/streaming/states/{rom_id}` | roms.read, assets.read | `get_state_picks` | `backend/endpoints/streaming.py:465` |
| POST | `/sync/devices/{device_id}/push-pull` | devices.write | `trigger_push_pull` | `backend/endpoints/sync/__init__.py:660` |
| POST | `/sync/negotiate` | assets.read, devices.read | `negotiate_sync` | `backend/endpoints/sync/__init__.py:199` |
| COPY | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_copy` | `backend/endpoints/sync/retroarch.py:558` |
| DELETE, MOVE | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_delete` | `backend/endpoints/sync/retroarch.py:808` |
| GET, HEAD | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_get` | `backend/endpoints/sync/retroarch.py:405` |
| LOCK | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_lock` | `backend/endpoints/sync/retroarch.py:215` |
| MKCOL | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_mkcol` | `backend/endpoints/sync/retroarch.py:916` |
| OPTIONS | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_options` | `backend/endpoints/sync/retroarch.py:200` |
| PROPFIND | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_propfind` | `backend/endpoints/sync/retroarch.py:249` |
| PUT | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_put` | `backend/endpoints/sync/retroarch.py:581` |
| UNLOCK | `/sync/retroarch/{file_path:path}` | public (self-checked) | `retroarch_sync_unlock` | `backend/endpoints/sync/retroarch.py:240` |
| GET | `/sync/sessions` | devices.read | `get_sync_sessions` | `backend/endpoints/sync/__init__.py:610` |
| GET | `/sync/sessions/{session_id}` | devices.read | `get_sync_session` | `backend/endpoints/sync/__init__.py:633` |
| POST | `/sync/sessions/{session_id}/complete` | devices.write | `complete_sync_session` | `backend/endpoints/sync/__init__.py:528` |
| GET | `/tasks` | tasks.run | `list_tasks` | `backend/endpoints/tasks.py:223` |
| POST | `/tasks/run/{task_name}` | tasks.run | `run_single_task` | `backend/endpoints/tasks.py:345` |
| POST | `/tasks/scan` | tasks.run | `start_scan` | `backend/endpoints/tasks.py:432` |
| GET | `/tasks/status` | tasks.run | `get_tasks_status` | `backend/endpoints/tasks.py:256` |
| GET | `/tasks/{task_id}` | tasks.run | `get_task_by_id` | `backend/endpoints/tasks.py:301` |
| POST | `/token` | public (self-checked) | `token` | `backend/endpoints/auth.py:236` |
| GET | `/users` | users.read | `get_users` | `backend/endpoints/user.py:368` |
| POST | `/users` | no scope listed (route checks the caller itself) | `add_user` | `backend/endpoints/user.py:152` |
| GET | `/users/identifiers` | users.read | `get_user_identifiers` | `backend/endpoints/user.py:375` |
| POST | `/users/invite-link` | no scope listed (route checks the caller itself) | `create_invite_link` | `backend/endpoints/user.py:237` |
| GET | `/users/me` | me.read | `get_current_user` | `backend/endpoints/user.py:385` |
| POST | `/users/register` | public (self-checked) | `create_user_from_invite` | `backend/endpoints/user.py:309` |
| DELETE | `/users/{id}` | users.write | `delete_user` | `backend/endpoints/user.py:680` |
| GET | `/users/{id}` | users.read | `get_user` | `backend/endpoints/user.py:397` |
| PUT | `/users/{id}` | me.write | `update_user` | `backend/endpoints/user.py:460` |
| GET | `/users/{id}/avatar` | assets.read | `get_user_avatar` | `backend/endpoints/user.py:419` |
| POST | `/users/{id}/ra/refresh` | me.write | `refresh_retro_achievements` | `backend/endpoints/user.py:742` |

## Appendix B: docs pages consulted

- `https://docs.romm.app/latest/developers/device-sync-protocol/` (5.4.0)
- `https://docs.romm.app/latest/developers/api-authentication/`, `/client-api-tokens/`, `/websockets/`, `/api-reference/`, `/ssh-sync/`
- `https://docs.romm.app/latest/using/saves-and-states/`, `/using/devices/`, `/ecosystem/first-party-apps/`, `/ecosystem/feed-clients/`, `/ecosystem/retroarch-cloud-sync/`
- In-repo: `docs/BACKEND_ARCHITECTURE.md` (current with master, covers the 5.5 snapshots design in section 7.6a), `AGENTS.md`, `backend/**/*.spec.md`

Where the published docs and the code disagree (login route and body, pair-code TTL of 5 min vs 60 s), this reference follows the code.
