CREATE TABLE workspace (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    opened_at INTEGER NOT NULL
) STRICT;

-- UI state and settings, values as JSON. An empty workspace means app-wide.
CREATE TABLE state (
    workspace TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;

-- This machine's own value of a variable. scope is an environment or collection ID, or 'globals'.
-- An empty value means a script deleted the variable; the workspace file is not changed.
CREATE TABLE local_value (
    workspace TEXT NOT NULL,
    scope TEXT NOT NULL,
    name TEXT NOT NULL,
    value TEXT,
    PRIMARY KEY (workspace, scope, name)
) STRICT, WITHOUT ROWID;

-- Encrypted values. owner says who uses them: a variable scope, the vault, or an OAuth token.
CREATE TABLE secret (
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,
    info TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (owner, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE cookie_jar (
    workspace TEXT PRIMARY KEY,
    cookies TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE history (
    id INTEGER PRIMARY KEY,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- ID of the saved request, empty for a send from an unsaved tab.
    item TEXT,
    name TEXT NOT NULL,
    method TEXT NOT NULL,
    url TEXT NOT NULL,
    status INTEGER,
    elapsed REAL,
    size INTEGER,
    error TEXT,
    source TEXT NOT NULL,
    kept INTEGER NOT NULL DEFAULT 0,
    request TEXT NOT NULL,
    report TEXT NOT NULL
) STRICT;
CREATE INDEX history_by_time ON history (workspace, at DESC, id DESC);
CREATE INDEX history_by_item ON history (item, at DESC) WHERE item IS NOT NULL;

-- Separate so listing history does not read through large responses.
CREATE TABLE history_body (
    history INTEGER PRIMARY KEY REFERENCES history (id) ON DELETE CASCADE,
    body BLOB NOT NULL
) STRICT;

CREATE TABLE run (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- ID of the collection or folder that was run.
    target TEXT NOT NULL,
    name TEXT NOT NULL,
    environment TEXT,
    source TEXT NOT NULL,
    config TEXT NOT NULL,
    summary TEXT NOT NULL
) STRICT;
CREATE INDEX run_by_time ON run (workspace, at DESC);
CREATE INDEX run_by_target ON run (target, at DESC);

CREATE TABLE run_item (
    run TEXT NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    iteration INTEGER NOT NULL,
    item TEXT NOT NULL,
    failed INTEGER NOT NULL,
    report TEXT NOT NULL,
    body BLOB,
    PRIMARY KEY (run, seq)
) STRICT;

CREATE TABLE trash (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Where to put it back, as JSON.
    origin TEXT NOT NULL
) STRICT;
CREATE INDEX trash_by_time ON trash (workspace, removed_at DESC);

-- Tabs being edited, so a sudden exit loses no typed text.
CREATE TABLE draft (
    workspace TEXT NOT NULL,
    id TEXT NOT NULL,
    draft TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, id)
) STRICT, WITHOUT ROWID;
