-- No released version ever wrote to these two tables.
DROP TABLE run_item;
DROP TABLE run;

CREATE TABLE run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    -- IDs of what was run, as JSON.
    targets TEXT NOT NULL,
    environment TEXT,
    environment_name TEXT NOT NULL,
    -- 'app', or the producer of an imported results file.
    source TEXT NOT NULL,
    state TEXT NOT NULL,
    elapsed REAL NOT NULL DEFAULT 0,
    config TEXT NOT NULL,
    -- Requests in the run, as JSON.
    items TEXT NOT NULL,
    counts TEXT NOT NULL,
    -- Empty while the run is unfinished or was interrupted.
    summary TEXT,
    removed_at INTEGER
) STRICT;
CREATE INDEX run_by_time ON run (workspace, id DESC);

-- The light part, enough for a list row.
CREATE TABLE run_item (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    row TEXT NOT NULL,
    PRIMARY KEY (run, seq)
) STRICT, WITHOUT ROWID;

-- The heavy part, read only when a request is opened. Compressed.
CREATE TABLE run_detail (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    detail BLOB NOT NULL,
    body BLOB,
    PRIMARY KEY (run, seq)
) STRICT;