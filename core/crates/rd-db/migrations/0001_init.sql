-- RommDeck schema v1 (Milestone 1). See docs/design/02-romm-library.md, 03-save-sync.md, 04-emulators-launching.md.
-- Conventions: timestamps are ISO-8601 UTC strings; JSON columns hold arrays/objects as text;
-- booleans are 0/1; RomM ids are kept as-is and scoped by server_id.

CREATE TABLE server (
    id                        INTEGER PRIMARY KEY,
    name                      TEXT NOT NULL,
    base_urls                 TEXT NOT NULL,            -- JSON array, preferred first
    version                   TEXT,
    capabilities              TEXT NOT NULL DEFAULT '{}', -- JSON from heartbeat
    user_id                   INTEGER,
    username                  TEXT,
    device_id                 TEXT,                     -- RomM device id from pairing
    client_device_identifier  TEXT NOT NULL,            -- our stable per-install UUID
    token_ref                 TEXT,                     -- key of the token in the OS keystore
    paired_at                 TEXT,
    last_refresh_at           TEXT,
    last_full_sync_at         TEXT
);

CREATE TABLE sync_watermark (
    server_id  INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    entity     TEXT NOT NULL,                           -- platforms | roms | collections | smart_collections | play_sessions
    value      TEXT NOT NULL,                           -- server time
    PRIMARY KEY (server_id, entity)
);

CREATE TABLE platform (
    server_id     INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    id            INTEGER NOT NULL,
    slug          TEXT NOT NULL,
    fs_slug       TEXT NOT NULL,
    name          TEXT NOT NULL,
    display_name  TEXT,
    rom_count     INTEGER NOT NULL DEFAULT 0,
    category      TEXT,
    generation    INTEGER,
    logo_path     TEXT,
    updated_at    TEXT,
    removed_at    TEXT,
    PRIMARY KEY (server_id, id)
);

CREATE TABLE game (
    server_id           INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    id                  INTEGER NOT NULL,
    platform_id         INTEGER NOT NULL,
    name                TEXT NOT NULL,
    sort_name           TEXT NOT NULL,
    slug                TEXT,
    fs_name             TEXT NOT NULL,
    fs_name_no_ext      TEXT NOT NULL,
    fs_extension        TEXT,
    summary             TEXT,
    release_date        INTEGER,                        -- epoch ms
    alternative_names   TEXT NOT NULL DEFAULT '[]',
    genres              TEXT NOT NULL DEFAULT '[]',
    franchises          TEXT NOT NULL DEFAULT '[]',
    companies           TEXT NOT NULL DEFAULT '[]',
    regions             TEXT NOT NULL DEFAULT '[]',
    languages           TEXT NOT NULL DEFAULT '[]',
    tags                TEXT NOT NULL DEFAULT '[]',
    cover_small         TEXT,
    cover_large         TEXT,
    cover_url           TEXT,
    screenshots         TEXT NOT NULL DEFAULT '[]',
    ra_id               INTEGER,
    title_id            TEXT,
    save_target         TEXT,
    has_multiple_files  INTEGER NOT NULL DEFAULT 0,
    fs_size_bytes       INTEGER NOT NULL DEFAULT 0,
    missing_from_fs     INTEGER NOT NULL DEFAULT 0,
    sibling_key         TEXT,
    updated_at          TEXT,
    removed_at          TEXT,
    PRIMARY KEY (server_id, id)
);
CREATE INDEX game_platform ON game(server_id, platform_id, sort_name);

CREATE TABLE game_file (
    server_id     INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    id            INTEGER NOT NULL,
    game_id       INTEGER NOT NULL,
    file_name     TEXT NOT NULL,
    rel_path      TEXT NOT NULL,                        -- path relative to the game's folder
    size          INTEGER NOT NULL,
    crc           TEXT,
    md5           TEXT,
    sha1          TEXT,
    category      TEXT,
    is_top_level  INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (server_id, id)
);
CREATE INDEX game_file_game ON game_file(server_id, game_id);
CREATE INDEX game_file_sha1 ON game_file(sha1);
CREATE INDEX game_file_md5 ON game_file(md5);

CREATE TABLE game_user (
    server_id    INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    game_id      INTEGER NOT NULL,
    rating       INTEGER,
    difficulty   INTEGER,
    completion   INTEGER,
    status       TEXT,
    backlogged   INTEGER NOT NULL DEFAULT 0,
    now_playing  INTEGER NOT NULL DEFAULT 0,
    hidden       INTEGER NOT NULL DEFAULT 0,
    last_played  TEXT,
    updated_at   TEXT,
    PRIMARY KEY (server_id, game_id)
);

CREATE TABLE collection (
    server_id    INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL,                         -- regular | smart
    id           INTEGER NOT NULL,
    name         TEXT NOT NULL,
    description  TEXT,
    is_favorite  INTEGER NOT NULL DEFAULT 0,
    is_public    INTEGER NOT NULL DEFAULT 0,
    owner        TEXT,
    updated_at   TEXT,
    removed_at   TEXT,
    PRIMARY KEY (server_id, kind, id)
);

CREATE TABLE collection_game (
    server_id      INTEGER NOT NULL,
    kind           TEXT NOT NULL,
    collection_id  INTEGER NOT NULL,
    game_id        INTEGER NOT NULL,
    PRIMARY KEY (server_id, kind, collection_id, game_id)
);

CREATE TABLE game_detail_cache (
    server_id   INTEGER NOT NULL,
    game_id     INTEGER NOT NULL,
    json        TEXT NOT NULL,
    fetched_at  TEXT NOT NULL,
    PRIMARY KEY (server_id, game_id)
);

-- Full-text search over the mirror (design 02 §2.8). Maintained by the library crate.
CREATE VIRTUAL TABLE game_fts USING fts5(
    name, alternative_names, fs_name, companies, genres, platform,
    server_id UNINDEXED, game_id UNINDEXED,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE library_root (
    id          INTEGER PRIMARY KEY,
    path        TEXT NOT NULL UNIQUE,
    label       TEXT,
    created_at  TEXT NOT NULL
);

CREATE TABLE install (
    server_id          INTEGER NOT NULL,
    game_id            INTEGER NOT NULL,
    root_id            INTEGER REFERENCES library_root(id),
    rel_path           TEXT,                            -- game file or folder, relative to the root
    linked_path        TEXT,                            -- absolute path for "linked" installs found in place
    state              TEXT NOT NULL,                   -- rd_model::InstallState
    files              TEXT NOT NULL DEFAULT '[]',      -- JSON [{file_id, rel_path, size, sha1, verified}]
    size_bytes         INTEGER NOT NULL DEFAULT 0,
    installed_at       TEXT,
    last_played_local  TEXT,
    error              TEXT,
    PRIMARY KEY (server_id, game_id)
);

CREATE TABLE download (
    id           INTEGER PRIMARY KEY,
    server_id    INTEGER NOT NULL,
    game_id      INTEGER NOT NULL,
    file_id      INTEGER NOT NULL,
    file_name    TEXT NOT NULL,
    target_path  TEXT NOT NULL,                         -- final absolute path
    size         INTEGER NOT NULL,
    received     INTEGER NOT NULL DEFAULT 0,
    sha1         TEXT,
    md5          TEXT,
    crc          TEXT,
    etag         TEXT,
    state        TEXT NOT NULL,                         -- queued | downloading | paused | verifying | done | failed | cancelled
    priority     INTEGER NOT NULL DEFAULT 0,
    attempts     INTEGER NOT NULL DEFAULT 0,
    error        TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);
CREATE INDEX download_state ON download(state, priority DESC, id);

CREATE TABLE emulator_install (
    id            TEXT PRIMARY KEY,                     -- catalog emulator id, or custom.<name>
    location      TEXT NOT NULL,                        -- executable path (desktop) or package name (Android)
    version       TEXT,
    detected_at   TEXT NOT NULL,
    user_added    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE player_preference (
    server_id   INTEGER NOT NULL,
    scope       TEXT NOT NULL,                          -- platform | game
    scope_id    TEXT NOT NULL,                          -- platform slug or game id
    player_id   TEXT NOT NULL,                          -- e.g. retroarch:snes9x
    PRIMARY KEY (server_id, scope, scope_id)
);

CREATE TABLE play_session (
    id             INTEGER PRIMARY KEY,
    server_id      INTEGER NOT NULL,
    game_id        INTEGER NOT NULL,
    player_id      TEXT NOT NULL,
    display_key    TEXT,
    process_ref    TEXT,                                -- pid (desktop) or package (Android)
    started_at     TEXT NOT NULL,
    last_seen_at   TEXT NOT NULL,                       -- heartbeat while running, for recovery
    ended_at       TEXT,
    duration_ms    INTEGER,
    end_reason     TEXT,                                -- exited | focus_returned | usage_stats | recovered | discarded
    save_work_done INTEGER NOT NULL DEFAULT 0,
    uploaded_at    TEXT                                 -- when POSTed to /api/play-sessions
);

CREATE TABLE save_version (
    id             INTEGER PRIMARY KEY,
    server_id      INTEGER NOT NULL,
    game_id        INTEGER NOT NULL,
    slot           TEXT NOT NULL,
    emulator       TEXT NOT NULL,
    ext            TEXT NOT NULL,
    content_hash   TEXT NOT NULL,
    identity_hash  TEXT NOT NULL,
    size           INTEGER NOT NULL,
    blob_path      TEXT NOT NULL,                       -- path inside the vault
    created_at     TEXT NOT NULL,
    source         TEXT NOT NULL,                       -- rd_model::SaveSource
    origin_device  TEXT,
    session_id     INTEGER,
    dirty          INTEGER NOT NULL DEFAULT 0,
    pinned         INTEGER NOT NULL DEFAULT 0,
    is_head        INTEGER NOT NULL DEFAULT 0,
    server_ref     TEXT,
    note           TEXT
);
CREATE INDEX save_version_line ON save_version(server_id, game_id, slot, emulator, ext, id);
CREATE UNIQUE INDEX save_version_one_head ON save_version(server_id, game_id, slot, emulator, ext) WHERE is_head = 1;

CREATE TABLE sync_ledger (
    server_id            INTEGER NOT NULL,
    game_id              INTEGER NOT NULL,
    slot                 TEXT NOT NULL,
    emulator             TEXT NOT NULL,
    ext                  TEXT NOT NULL,
    kind                 TEXT NOT NULL DEFAULT 'save', -- save | state:<name>
    server_kind          TEXT NOT NULL,                -- slot | channel
    server_ref           TEXT,
    agreed_local_hash    TEXT,
    agreed_server_hash   TEXT,
    held_snapshot_id     TEXT,
    agreed_at            TEXT,
    PRIMARY KEY (server_id, game_id, slot, emulator, ext, kind)
);

CREATE TABLE pending_conflict (
    id                INTEGER PRIMARY KEY,
    server_id         INTEGER NOT NULL,
    game_id           INTEGER NOT NULL,
    slot              TEXT NOT NULL,
    emulator          TEXT NOT NULL,
    ext               TEXT NOT NULL,
    context           TEXT NOT NULL,                    -- rd_model::ConflictContext
    local_version_id  INTEGER REFERENCES save_version(id),
    server_ref        TEXT,
    server_hash       TEXT,
    server_device     TEXT,
    server_time       TEXT,
    detected_at       TEXT NOT NULL,
    resolved_at       TEXT,
    resolution        TEXT                              -- rd_model::ConflictChoice
);

CREATE TABLE pending_intent (
    id          INTEGER PRIMARY KEY,
    server_id   INTEGER NOT NULL,
    kind        TEXT NOT NULL,
    payload     TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_error  TEXT
);

CREATE TABLE hash_cache (
    path      TEXT PRIMARY KEY,
    size      INTEGER NOT NULL,
    mtime_ns  INTEGER NOT NULL,
    md5       TEXT,
    sha1      TEXT,
    crc32     TEXT
);

CREATE TABLE setting (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL,                          -- JSON
    scope       TEXT NOT NULL,                          -- synced | local
    updated_at  TEXT NOT NULL
);
