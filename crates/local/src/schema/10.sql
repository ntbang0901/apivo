CREATE TABLE mock_run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    -- 'mock', or another kind of fake server.
    kind TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    -- 'app', 'cli', or 'run' when the mock lives only for one collection run.
    source TEXT NOT NULL,
    at INTEGER NOT NULL,
    ended_at INTEGER,
    state TEXT NOT NULL,
    port INTEGER NOT NULL,
    counts TEXT NOT NULL,
    removed_at INTEGER
) STRICT;
CREATE INDEX mock_run_by_owner ON mock_run (workspace, owner, id DESC);

CREATE TABLE mock_call (
    run INTEGER NOT NULL REFERENCES mock_run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    -- Member of a multi-service simulation.
    member TEXT,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status INTEGER NOT NULL,
    row TEXT NOT NULL,
    -- The heavy part, compressed.
    detail BLOB
) STRICT;
CREATE UNIQUE INDEX mock_call_by_seq ON mock_call (run, seq);
