-- Library mirror, download queue and firmware (docs/design/02-romm-library.md §2.4–2.6).

-- When RomM first catalogued the game (server time), for "Recently added".
ALTER TABLE game ADD COLUMN created_at TEXT;
CREATE INDEX game_created ON game(server_id, created_at);

-- Favourite and collection lookups by game; "Continue playing" by date.
CREATE INDEX collection_game_game ON collection_game(server_id, game_id);
CREATE INDEX game_user_last_played ON game_user(server_id, last_played);

-- What the download queue was asked for (JSON: categories, play_when_ready,
-- make_m3u, extract_archives), so a queued install survives a restart.
ALTER TABLE install ADD COLUMN options TEXT;

-- Per-file download bookkeeping. `etag` keeps a strong ETag; `last_modified`
-- is the If-Range fallback. `rel_path` is the file's path relative to the
-- library root. `next_attempt_at` holds a retry back-off (local time).
ALTER TABLE download ADD COLUMN last_modified TEXT;
ALTER TABLE download ADD COLUMN rel_path TEXT;
ALTER TABLE download ADD COLUMN next_attempt_at TEXT;
CREATE INDEX download_game ON download(server_id, game_id);

-- The server's firmware (BIOS) list, refreshed once a day (§2.4 step 5).
CREATE TABLE firmware (
    server_id        INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    id               INTEGER NOT NULL,
    platform_id      INTEGER NOT NULL,
    file_name        TEXT NOT NULL,
    file_path        TEXT,
    size             INTEGER NOT NULL DEFAULT 0,
    crc              TEXT,
    md5              TEXT,
    sha1             TEXT,
    is_verified      INTEGER NOT NULL DEFAULT 0,
    missing_from_fs  INTEGER NOT NULL DEFAULT 0,
    updated_at       TEXT,
    PRIMARY KEY (server_id, id)
);
CREATE INDEX firmware_platform ON firmware(server_id, platform_id);

-- When a periodic library job last ran (local time): `user_data` (the daily
-- per-user pass over the whole library) and `firmware`.
CREATE TABLE library_job (
    server_id    INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    job          TEXT NOT NULL,
    last_run_at  TEXT NOT NULL,
    PRIMARY KEY (server_id, job)
);
