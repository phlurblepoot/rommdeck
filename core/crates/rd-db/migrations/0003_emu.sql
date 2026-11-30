-- Emulators and launching (docs/design/04-emulators-launching.md §4.7).
-- Version 3 is reserved for rd-emu; version 2 belongs to another change and may land separately.

-- "Maybe open" marks for Android emulator packages. After an Android session ends, the emulator
-- may only be paused in the background with the game still loaded. While a package is marked,
-- background sync never writes that game's saves. A mark is replaced when another game launches
-- with the same package, and dropped after a device reboot (boot_id changes).
CREATE TABLE emulator_maybe_open (
    package     TEXT PRIMARY KEY,                       -- Android package name
    server_id   INTEGER NOT NULL,
    game_id     INTEGER NOT NULL,
    session_id  INTEGER,                                -- play_session.id that left it open
    marked_at   TEXT NOT NULL,
    boot_id     TEXT                                    -- boot the mark belongs to; NULL = unknown
);
CREATE INDEX emulator_maybe_open_game ON emulator_maybe_open(server_id, game_id);

-- Sessions still open, for start-up recovery and end detection.
CREATE INDEX play_session_open ON play_session(process_ref) WHERE ended_at IS NULL;
