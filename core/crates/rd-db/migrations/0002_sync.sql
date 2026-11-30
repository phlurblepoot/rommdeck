-- RommDeck schema v2: save-sync engine bookkeeping (docs/design/03-save-sync.md).

-- The version a save version was derived from on this device: the head when a
-- session, adoption or restore produced it. NULL for downloads, imports and
-- copies. A confirmed upload of a version also confirms the dirty ancestors it
-- supersedes (the progress it contains). Not a foreign key: pruning may remove
-- a parent, and the chain then simply ends.
ALTER TABLE save_version ADD COLUMN parent_id INTEGER;

-- Games with sync work that could not finish: offline, server state unknown,
-- unreadable save location, failed transfer, or an open conflict. Background
-- reconcile and the Sync center read it. One row per game; cleared when a
-- reconcile of the game completes with nothing left to do.
CREATE TABLE sync_pending (
    server_id        INTEGER NOT NULL,
    game_id          INTEGER NOT NULL,
    reason           TEXT NOT NULL,     -- offline | server_unknown | unreadable | upload_failed | download_failed | conflict | busy
    detail           TEXT,
    since            TEXT NOT NULL,     -- first time the game became pending (for the 24 h banner)
    attempts         INTEGER NOT NULL DEFAULT 0,
    last_attempt_at  TEXT,
    PRIMARY KEY (server_id, game_id)
);

CREATE INDEX pending_conflict_open ON pending_conflict(server_id, game_id) WHERE resolved_at IS NULL;
CREATE INDEX play_session_game ON play_session(server_id, game_id);
CREATE INDEX play_session_outbox ON play_session(server_id, id) WHERE uploaded_at IS NULL;
CREATE INDEX save_version_hash ON save_version(server_id, game_id, content_hash);
