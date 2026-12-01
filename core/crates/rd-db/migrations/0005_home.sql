-- Home layouts (docs/design/05-ui.md §5.2): one per server and size class,
-- so a phone layout never overwrites the PC layout. Synced whole in
-- Milestone 4 (03-save-sync.md §3.17); `updated_at` is for last-writer-wins.

CREATE TABLE home_layout (
    server_id    INTEGER NOT NULL REFERENCES server(id) ON DELETE CASCADE,
    size_class   TEXT NOT NULL,                 -- handheld | tablet | desktop | tv
    version      INTEGER NOT NULL,              -- layout format (rd_core::home::LAYOUT_VERSION)
    zoom         INTEGER NOT NULL,              -- 1-5; with the size class, the number of rows
    scroll_mode  TEXT NOT NULL,                 -- continuous | paged
    edited       INTEGER NOT NULL DEFAULT 0,    -- 0 while it is the untouched first-run layout
    tiles        TEXT NOT NULL,                 -- JSON [{content, col, row, size}]
    updated_at   TEXT NOT NULL,
    PRIMARY KEY (server_id, size_class)
);
