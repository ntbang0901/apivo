-- Saved versions of each item, to review and restore without Git.
CREATE TABLE change (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    parent TEXT,
    action TEXT NOT NULL,
    -- First and last save of a merged series.
    started_at INTEGER NOT NULL,
    at INTEGER NOT NULL,
    hash BLOB NOT NULL,
    -- The file's text, zlib compressed.
    body BLOB NOT NULL
);
CREATE INDEX change_by_item ON change (workspace, item, id);
CREATE INDEX change_by_time ON change (workspace, at);
