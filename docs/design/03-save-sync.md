# 3. Save and state sync

This is the part of RommDeck that must never be wrong. The design takes its rules from two places. One is Argosy maintainers' own audit of their save sync (`docs/save-sync-flow.md` in argosy-launcher), which lists dozens of real failure modes. The other is what NeoStation learned building RomM sync. References: `docs/research/argosy.md` §2.5–2.6, `docs/research/neostation.md` §2.3 and §2.6, and `docs/research/romm-api.md` §5–6.

## 3.1 Goals and guarantees

- **No save is ever lost.** Every version of a save that existed on this device stays recoverable from the local vault until the retention policy prunes it. Retention never prunes a version that has not reached the server, a pinned version, or one involved in an open conflict.
- **Saves follow the player.** Play on the handheld, then pick up on the PC.
- **Launching is never held hostage.** Pre-launch sync has a short budget. Offline, the game starts on the local save immediately.
- **The user is asked only about real conflicts**, meaning both sides changed since they last agreed.
- **Interoperable where possible** with RomM's browser player and stock RetroArch cloud sync (see §3.4).

## 3.2 Rules

1. **One lock per game and slot.** Launch, sync, restore and conflict resolution all take it.
2. **One locator, one hasher, one writer.** Argosy had five code paths writing save bytes and four hashing them, and they disagreed.
3. **The writer always backs up first.** Before it replaces bytes on disk, the current bytes go into the vault, unless the vault already holds them.
4. **Unreadable is not absent.** If a save location cannot be read, RommDeck takes no server action for that game.
5. **Unknown server state blocks server actions.** If RommDeck cannot list or negotiate, it queues the work and does not guess.
6. **Device clocks never decide anything.** Decisions use content hashes plus the server's own baselines. Timestamps are only shown to the user.
7. **The ledger moves only on confirmed transfers.** It advances only after an upload succeeds or a download has been written, re-hashed and acknowledged. A plain fetch never moves it. (Argosy overwrote its "last uploaded hash" on every fetch and so missed real conflicts.)
8. **Every launch path goes through pre-launch sync.** There is one launch function (see [04](04-emulators-launching.md)).
9. **Session end is durable.** The save is cached into the vault first. A version is marked clean only after its upload succeeds. Conflicts are written to the database, never held only in memory.
10. **Hardcore is its own line.** RetroAchievements hardcore saves have their own slot key and are never silently replaced by a softcore save.

## 3.3 What syncs

| Data | RomM 5.4 | RomM 5.5 | Milestone |
|---|---|---|---|
| Battery saves (SRAM, per-game memory cards, save folders) | `/api/saves` slots + `/api/sync/negotiate` | Channels and snapshots | M1 (RetroArch), M4 (standalone emulators) |
| Save states | `/api/states`, compared client-side | The snapshot's state bank | M4 |
| Screenshots of saves and states | Upload parts | Snapshot parts | M4 |
| Play sessions | `/api/play-sessions` | Same | M1 (upload), M4 (pull) |
| "Now playing" presence | `/api/activity/heartbeat` | Same | M4 |
| Favourites, collections | Collections API | Same | M4 |
| Rating, status, backlog, completion | `PUT /api/roms/{id}/props` | Same | M4 |
| App settings | `ui_settings` (namespaced) | Same | M4 |
| Themes, overlays, layouts | WebDAV `config/` area | Same | M5 |

## 3.4 Identity and naming

| Concept | Value |
|---|---|
| Game | The RomM `rom_id` |
| ROM file (for 5.5 channels) | The `rom_file_id` of the file the emulator opened. For multi-disc games RommDeck uses the first disc's file id, so the key stays the same whichever disc is in. |
| Slot | `autosave` for the main line. `hardcore` for the RetroAchievements hardcore line (on 5.5, a channel with `is_hardcore`). Named playthroughs created by "Keep both" or by the user get their own slot names. |
| Emulator label (proposal P4) | **RetroArch: the libretro core id** as RomM uses it (`snes9x`, `mgba`, `mednafen_psx_hw`, …). This is the naming of RomM's own web player and of its RetroArch WebDAV sync (`backend/handler/sync/retroarch/emulator_names.py`), so saves move between RommDeck, RomM's browser player and stock RetroArch. **Standalone emulators: the catalog's emulator id** (`duckstation`, `ppsspp`, `dolphin`, `melonds`, `azahar`, …), aligned with sigil's ids where it has them. A label is the same on every device and every OS. |
| Lineage | (emulator label, file extension). Versions in different lineages are not interchangeable. Converting between them (through sigil or 5.5's `?core=` download) is a later feature. |
| Device | The `device_id` RomM assigned during pairing |

## 3.5 Finding save files

- Each player in the emulator catalog has a **save profile**:
  - candidate directories (with tokens such as `{retroarch.savefile_directory}`);
  - how a game's files are named or found: from the ROM name, the title id, or a game code;
  - the unit's shape: one file, several files, or a folder;
  - where states live and how they are named.
- **RetroArch** (Milestone 1):
  - RommDeck parses `retroarch.cfg` for `savefile_directory`, `savestate_directory`, `savefiles_in_content_dir` and the "sort saves by core / by content directory" flags, plus their state equivalents.
  - The save path is `<base>/[<content dir>/][<core folder>/]<rom stem>.srm`. The core folder is the libretro *core name* (for example `Snes9x`), not the core id.
  - A flag the config leaves out, or no readable config at all, takes RetroArch's own default (`config.def.h`). Since RetroArch 1.16 that sorts saves and states by core, so a default Windows install keeps a zipped SNES game's save in `<RetroArch>\saves\Snes9x\<zip stem>.srm`.
  - A real-time-clock companion (`.rtc`) makes the unit multi-file.
- **Standalone emulators** (Milestone 4):
  - Through **sigil** (argosy-sigil, MPL-2.0) where it supports the emulator: title-id systems, folder saves, and shared memory cards from which one game's saves are extracted.
  - Otherwise through RommDeck's own save rules.
- **The user can override** the location per emulator, per platform or per game.
- **Matching is exact.** The ROM stem is matched on a word boundary, so "Game" never matches "Game [Hack]". RommDeck never fuzzy-searches a shared folder by title.

## 3.6 The save vault

The vault is a content-addressed store of save units under `<app data>/vault/`. A multi-file unit is stored as a zip.

`save_version` table:

| Column | Meaning |
|---|---|
| `game_id`, `slot`, `lineage` | Which line this version belongs to |
| `content_hash` | RomM-compatible content hash (§3.8) |
| `identity_hash` | Hash ignoring RTC/clock members. Provided by the 5.5 server or by sigil; until then equal to `content_hash`. |
| `size`, `created_at` | `created_at` is shown to the user and never used to decide |
| `source` | `session`, `download`, `adopted`, `restore` or `import` |
| `origin_device` | Which device produced it |
| `dirty` | Not yet confirmed on the server |
| `pinned` | Kept forever: a restore point the user chose |
| `server_ref` | Server save id or snapshot id, once known |

- **Head.** Exactly one version per (game, slot) is the *head*: the version that should be on disk.
- **Disk check**, run before launch and during reconciliation:
  - The disk hash equals the head: nothing to do.
  - It equals a version written during the last session: that version becomes the head (progress, not drift).
  - It is unknown, for example because the user played in RetroArch directly: by default RommDeck **adopts** it as a new dirty version and head (proposal P5). The previous head stays in the vault.

    A *protect* setting is available for people who only play through RommDeck. It backs up the unknown bytes and puts the head back on disk.
- **Retention:** the last 10 versions per (game, slot), plus every dirty version, every pinned version and every version in an open conflict. The number is configurable.
- **Save history** on the game page lists the versions with time, device, source, size and the play time of the session that produced them, and why retention keeps each one: the first of head, pinned, unsynced, open conflict, or among the newest N; otherwise the next prune may remove it (`rd_sync::history::retention`, which pruning uses too). From there the user can:
  - **Restore** a version. This writes it as a new head and uploads it as a new version, so other devices follow. Precisely (`rd_sync::history::plan_restore`, then `SyncEngine::restore_version`, under the game's lock):
    - It is refused while the game runs (or a crashed session is not recovered), when the save location is unknown or unreadable, when the version belongs to another lineage (another emulator or file type: the player could not read it), and while a conflict is open on the line (answer it first). Restoring the bytes the disk already holds does nothing.
    - Otherwise the disk check runs first (unknown bytes are adopted, P5), the writer writes the version (backing up what is on disk), and it is recorded as a **new** version: source `restore`, dirty, the head, `parent_id` the version restored. A version from another playthrough of the same game and lineage is copied into the line being played (with no parent, since it crosses lines). Sync then runs at once, within the pre-launch budget.
    - **A restore is a local change whatever its bytes.** Until the server confirms it, the decision (§3.10) reads a restored head as L ≠ A, even when it brings back exactly the version the ledger agreed on, and as played here (`DecisionInput::restored`). So it uploads when the server has not moved, is recorded as agreed when the server already holds those bytes, and becomes a conflict when another device moved the line on meanwhile. It is never silently replaced by a download, a followed deletion or a first-sync download, which the plain hash table would choose when L = A.
    - **Nothing is deleted.** The head a restore replaces stays in the vault. It is not the restore's ancestor, so confirming the restore does not mark it clean: if it never reached the server it stays unsynced and is kept, like a version abandoned by "Use theirs" (§3.19 rule 1).
  - **Pin** a version (`plan_pin`): retention never prunes it. On a 5.5 channel line its snapshot is pinned on the server too (§3.13), best effort: when the server cannot be reached the pin holds here, the UI says so, and pinning again sends it again. A 5.4 save has no server pin. Unpinning reverses both.
  - **Export** a version to a file: its bytes as stored (a multi-file unit as its zip), named `<game> - <slot> - <YYYY-MM-DD HH.MM.SS> UTC.<ext>` (`zip` for a multi-file unit), never replacing a file already there (` (2)` and so on are added).

## 3.7 The ledger

`sync_ledger`, one row per (game, slot, lineage):

| Column | Meaning |
|---|---|
| `server_kind` | `slot` (5.4 API) or `channel` (5.5 API) |
| `server_ref` | Save id or channel id |
| `agreed_local_hash` | What this device had when it last agreed with the server |
| `agreed_server_hash` / `held_snapshot_id` | What the server had at that moment (5.5: the snapshot this device holds) |
| `agreed_at` | For display only |

The server keeps its own per-device baseline too (5.4 `device_save_sync`, 5.5 `device_channel_sync`). RommDeck's ledger lets it decide offline, handle states (which have no server-side negotiation on 5.4), and cross-check the server's verdicts.

## 3.8 Hashing

- **Content hash (RomM-compatible).** A single file uses the MD5 of its bytes. A multi-file unit (zip) uses the MD5 of the lines `<entry name>:<entry md5>`, sorted by name and joined with `\n`. This matches the server's `assets_handler`. It is implemented once, and integration tests compare it with hashes the server computes.
- **Identity hash:** see §3.6.
- **Hash cache.** Hashes are cached by (path, size, mtime), so large saves are not re-hashed when nothing changed.

## 3.9 When sync runs

| Trigger | What happens | Budget |
|---|---|---|
| **Before launch** | Disk check, then decide for this game: pull a newer server save, or ask about a conflict | 5 s, extended while the server keeps answering (20 s maximum). Offline or failing: launch on the local save and mark the game "sync pending". |
| **During play** | A file watcher caches each new save write into the vault as a dirty version. Nothing is uploaded mid-session. | n/a |
| **Session end** | Cache, then push, then acknowledge, then upload the play session. Runs in the background; the UI is free immediately. | n/a |
| **App start / reconnect** | Reconcile every installed game that has pending work or unknown state. On 5.4 this negotiates up to 500 `rom_ids` per call. | Background |
| **Periodic** | Every 6 hours while running. On Android also a WorkManager job, which only uploads. | Background |
| **Library refresh** (5.5) | `GET /channels` for installed games' file ids in batches, comparing each `current_snapshot_id` with what this device holds | Background |
| **After a download** | Pull the server's save for the newly installed game | Background |
| **Manual** | "Sync now" in the Sync center, and "Check saves" on a game | n/a |

Outside pre-launch, server-to-disk writes only happen when the game is not running and not "maybe open". "Maybe open" applies on Android, where RommDeck cannot tell whether an emulator still has the game loaded (see [04](04-emulators-launching.md#47-sessions-and-knowing-when-a-game-ends)).

## 3.10 The decision

A pure function decides from four hashes:
- **L**: the local head, after the disk check.
- **A**: the agreed local hash in the ledger.
- **S**: the server's current hash, or on 5.5 its current snapshot.
- **B**: the agreed server hash, or the snapshot this device holds.

| Situation | Action |
|---|---|
| L = A and S = B | Nothing |
| L ≠ A and S = B | **Upload** |
| L = A and S ≠ B | **Download** (back up first) |
| L ≠ A, S ≠ B, L = S | Same bytes on both sides. Record agreement. |
| L ≠ A, S ≠ B, L ≠ S | **Conflict** |
| No ledger, server empty | Upload |
| No ledger, server has a save, L = S | Record agreement |
| No ledger, server has a save, and this device has never played the game | Download. The local file is kept in the vault. This covers a blank save an emulator just created on a new device (NeoStation's rule for memory cards, generalised). |
| No ledger, server has a save, this device has played the game, L ≠ S | Conflict |
| No local save, server has one | Download |
| Server deleted the line, L = A | Follow the deletion: move the local save into the vault |
| Server deleted the line, L ≠ A | Conflict |

A head restored from the save history that the server has not confirmed yet counts as L ≠ A, whatever its bytes (§3.6).

On 5.4 the server's negotiate verdict is the primary input, cross-checked against the table. If the server says "download" but L ≠ A, RommDeck treats it as a conflict, because the local save is dirty (Argosy's rule).

## 3.11 Conflicts

The decision (owner): resolve on its own when only one side changed, and ask on a real conflict.

- **What the prompt shows:** the game and slot, plus for each side the device name, the time, the play time of the session that produced it, and its screenshot when there is one.
- **Choices:**
  - **Keep mine:** upload the local version as the new head. The server's version stays in server history.
  - **Use theirs:** download the server version. The local version stays in the vault.
  - **Keep both:** the local version moves to a new playthrough ("From <device>, <date>") and the server version becomes the head here.

  All three are safe because of the vault and server history.
- **Default focus:** "Use theirs" before a launch, since you usually played elsewhere last. "Keep mine" at session end, since you just played here.
- **Timing:**
  - Pre-launch conflicts are asked immediately, with a fourth option, "Play without syncing".
  - Conflicts found in the background are stored in `pending_conflict` and shown as a badge on the game and in the Sync center. They are never resolved automatically.
- **Hardcore:** replacing a hardcore save with a softcore one is a separate prompt and never automatic.

## 3.12 RomM 5.4: negotiate and slots

Pre-launch for game G with lineage E:

```mermaid
sequenceDiagram
  participant R as RommDeck
  participant S as RomM 5.4
  R->>R: lock(G), disk check → head L
  R->>S: POST /api/sync/negotiate {saves:[{rom_id:G, slot:"autosave", emulator:E, content_hash:L, …}], rom_ids:[G], emulators:[E]}
  S-->>R: session_id, operations[]
  alt download
    R->>S: GET /api/saves/{id}/content?device_id=…&optimistic=false
    R->>R: write (backup first), re-hash
    R->>S: POST /api/saves/{id}/downloaded {device_id, content_hash}
  else upload
    R->>S: POST /api/saves?rom_id=G&slot=autosave&emulator=E&device_id=…&content_hash=L&overwrite=false
    Note over R,S: 409 means the slot moved since this device's baseline, so treat it as a conflict
  else conflict
    R->>R: conflict flow (§3.11)
  end
  R->>S: POST /api/sync/sessions/{id}/complete {operations_completed, operations_failed, play_sessions}
  R->>R: update ledger, unlock(G)
```

Notes:
- The upload file name is `<rom stem>.<ext>`. The server adds a datetime tag to slotted saves. RommDeck always writes to the path it computes locally and never uses the server's file name as a path (NeoStation's lesson).
- On 5.4, **Keep mine** uploads with `overwrite=true`, and **Keep both** uploads the local version to a new slot name.
- Slot history on the server is capped at 50 versions per lineage. Autosave uploads ask the server to auto-clean beyond that.
- The `emulator` label never changes between uploads for the same line (§3.4).
- **Negotiate rarely reports conflicts between devices on a real server.** Every slotted upload creates a new save row, and a device has no baseline for another device's row, so negotiate falls back to timestamps. The guard that works is the upload itself: `overwrite=false` with `device_id` answers 409 when the slot has moved since this device last synced, including a first upload into a slot another device filled. RommDeck therefore trusts its own hash table (§3.10) and the 409, never negotiate's verdict alone.
- **Server timestamps have one-second resolution.** Changes within the same second as a sync can look unchanged to negotiate, so hashes decide.

## 3.13 RomM 5.5: channels and snapshots

Used when the heartbeat reports `SAVE_SYNC`.

- **Channels.** One per (ROM file, label). The `default` label is the autosave line, and the hardcore line is a channel with `is_hardcore`. RommDeck creates a channel with a client-chosen UUIDv7 when none exists, which works offline too.
- **Discovery.** `GET /api/channels?rom_file_id=…&device_id=…`, batched, returns each channel with its current snapshot inline.
- **Push.**
  1. `POST /api/snapshots` with a manifest: `rom_file_id`, `channel_id`, `expected_current_id` = the snapshot this device holds, `parent_snapshot_id`, the save hash and shape, the state bank `{core: {slot: hash}}`, and the emulator and core names and versions.
  2. If the server answers **400 `missing`**, send only the listed parts.
  3. On 201 or 200, record the new snapshot as held.
- **409 (branched).** The server already stored RommDeck's push as a branch and returns `{current, branch}`.
  - **Keep mine:** push again with `expected_current_id = current.id`.
  - **Use theirs:** pull the current snapshot. Ours stays as the server branch (kept 30 days) and in the vault.
  - **Keep both:** create a channel labelled "<device> <date>" and push our content there.
- **Pull.**
  1. `GET /api/snapshots/{id}`.
  2. Download the save and states through `/api/saves/{id}/content` and `/api/states/{id}/content`.
  3. Write them (backup first).
  4. `GET /api/snapshots/{id}?hold=true` to record that this device holds it.
- **Pins.** Pinning a version in the vault pins its snapshot on the server (`PATCH /api/snapshots/{id} {is_pinned}`), so the server's retention (10 per channel) keeps it. Only a version the server confirmed has a snapshot to pin; see §3.6 for what happens offline.
- **Hardcore.** RommDeck never sends `approve_hardcore_downgrade` without the user's explicit choice.

## 3.14 Save states

- **What syncs:** the auto state and numbered slots. A setting offers *All*, *Auto state only* or *Off*. States can be large (PS2, GameCube), so there is a size warning, and an option to sync states only on Wi-Fi.
- **On 5.5:** states travel in the snapshot's state bank, together with the save they belong to. A state and its save are therefore always consistent.
- **On 5.4:** `/api/states` has no history and no conflict check, and a re-upload with the same file name overwrites the server copy.
  - RommDeck keeps a ledger row per state file and applies the same decision table. **RomM 5.4.1 reports no `content_hash`, `origin_device_id` or `channel_id` for states** (verified against 5.4.1), so RommDeck downloads and hashes server states itself on 5.4. 5.5 reports all three.
  - **Keep both** uploads ours under a distinct name (`<stem>.<device>-<date>.state`).
- **Core guard:** a state recorded by a different core is never applied. RommDeck checks the server's `core` field and, for RetroArch, the state file header.
- **Auto state versus a newer save.** If RommDeck pulls a save that is newer than the local auto state, that old auto state could load and silently roll back progress. On 5.4, RommDeck therefore moves it into the vault and removes it from disk; on 5.5 the snapshot keeps the two consistent anyway.

## 3.15 Play time

- **Recording.** RommDeck records a session from launch to the detected end (see [04](04-emulators-launching.md#47-sessions-and-knowing-when-a-game-ends)), counting active time only: screen off and sleep are excluded.
- **Uploading.** Sessions go to an outbox table and are uploaded with `POST /api/play-sessions` in batches of up to 100. Start times are in whole seconds UTC, so a retry is de-duplicated by the server. On 5.4 they can also ride along with the sync-session completion.
- **Other devices' sessions** are pulled every 15 minutes and on refresh (`GET /api/play-sessions?start_after=…`). A game's total is the sum of all sessions from all devices; RomM has no total endpoint.
- **Now playing.** `POST /api/activity/heartbeat` every 60 seconds while a game runs and the server is reachable, then `DELETE` at the end.

## 3.16 Favorites, collections, ratings and status

- Local actions become **intents** in a pending queue: add or remove a favourite, add or remove from a collection, set a property. They are applied in order when online.
- Property writes send only the changed field (`PUT /api/roms/{id}/props`), so two devices editing different fields do not clobber each other. RomM has no version check, so for the same field the last write wins.
- The server is the truth. The mirror is refreshed from the server, and intents only replay what this device did. This avoids Argosy's bug where a favourite removed on another device came back.

## 3.17 App settings, themes and layouts

Settings fall into two classes:

| Class | Examples | Sync |
|---|---|---|
| **Synced** | Theme choice and mix, overlay assignments and per-game overrides, home layouts, library view preferences, button layout (Xbox or Nintendo), per-game emulator preference (as an emulator id, ignored where that emulator is unavailable), per-game and per-platform launch-screen rules (they reference roles, not displays) | Yes |
| **Device-local** | Library roots, emulator install paths, display profiles (they describe this device's hardware), download settings, credentials | Never |

- **Home layouts are stored per size class** (handheld, tablet, desktop, TV), so a phone layout never overwrites the PC layout.
- **Storage (proposal P6, to verify on 5.4 in Milestone 4):**
  - **Settings:** a versioned JSON document `{schema, data, per-key timestamps}` under the key `rommdeck` inside the user's `ui_settings`. RomM replaces `ui_settings` whole, so RommDeck reads, modifies and writes it back, preserving keys that belong to RomM's web UI. Merges are last-writer-wins per key.
  - **Files** (user theme packs, custom overlay images, custom art): under `config/rommdeck/` in RomM's WebDAV area (`/api/sync/retroarch/config/…`), which stores opaque per-user files. A small manifest of hashes means only changed files move.
  - **Fallback**, if either turns out to be unsuitable: settings-only sync, plus a manual "export / import my setup" bundle.

## 3.18 Failure handling

| Failure | Behaviour |
|---|---|
| Server unreachable at launch | Launch on the local save; the game shows "sync pending"; reconcile later |
| Upload fails | The version stays dirty in the vault and retries with backoff on reconnect. A banner appears if anything has been pending for more than 24 hours. |
| Download interrupted | Discard the temporary file; the disk is untouched |
| Writing to the save location fails | Put the original bytes back from the backup and report it |
| Save location unreadable | No server action for that game. The Sync center shows "Can't read saves for <game>" with a link to fix it. |
| Android: the emulator may still have the game open | No downloads except at launch. After a launch-time download, RommDeck re-checks the file later. If the emulator wrote the old bytes back, RommDeck re-baselines and tells the user to quit the game in the emulator first (NeoStation's guard). |
| RommDeck killed mid-session | On the next start, session recovery caches and pushes the save |
| Hash mismatch after download | Discard, retry once, then report |
| 401 from the server | Stop syncing, keep the queue, and prompt to reconnect |

## 3.19 Details settled during implementation

These came out of building `rd-sync` (Milestone 1) and are now part of the spec.

1. **Superseded versions count as confirmed.** When a version uploads, its earlier dirty ancestors on this device (tracked through `save_version.parent_id`) are marked clean too, so mid-session saves are not kept forever. A local version abandoned by "Use theirs" stays dirty, so it is kept.
2. **An open conflict holds its line.** While a conflict is open, nothing on that line uploads or downloads automatically. If both sides later end up with identical bytes, the conflict closes as `obsolete`.
3. **"Use theirs" and "Keep both" take the server's current save.** On 5.4 they negotiate again and download the server's current save, which may be newer than the one shown in the prompt.
4. **"Has played here" means RommDeck saw it.** A recorded play session or a session-produced version counts. A save that was only adopted from disk does not.
5. **The hash table wins.** If the server's verdict and the hash table disagree, the table decides. A server verdict of download, conflict or delete can only turn a planned upload into a conflict.
6. **Missing saves are refilled.** Negotiate always sends `restore_unlisted=true`, so a save missing locally comes back as a download rather than counting as a deletion.
7. **RomM 5.4.1's upload guard covers the whole slot.** It does not distinguish emulator or file type, so two devices using different emulators on the same `autosave` slot would keep getting 409s, which show up as conflicts. RomM 5.5 narrows the guard to emulator and core. Until the server is on 5.5, keep each game on one emulator lineage across devices.
8. **A play session lasts at least one second.** RomM rejects a whole play-session batch (422) when a session's end equals its start, which whole-second truncation produces for very short sessions. RommDeck stores `end >= start + 1 s`.
9. **A restore is a local change, and replaces nothing.** See §3.6: until the server confirms a restored head, the decision reads it as changed even when it equals the agreed version (otherwise restoring the last synced save after unsynced progress would read as "nothing to do" and stay waiting for ever, or be replaced by another device's newer save without a question), and the head it replaced keeps its unsynced flag.
