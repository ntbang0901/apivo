CREATE TABLE remote (                       -- a server this machine knows
    id TEXT PRIMARY KEY,                    -- the server's own identifier
    address TEXT NOT NULL,
    pin BLOB,                               -- NULL means the operating system trusts the certificate
    name TEXT NOT NULL,
    added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE remote_session (
    remote TEXT NOT NULL REFERENCES remote (id) ON DELETE CASCADE,
    account TEXT NOT NULL,
    client TEXT NOT NULL,                   -- app | cli
    login TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (remote, account, client)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_link (
    workspace TEXT PRIMARY KEY,             -- ID in s1post.db, not the ID in s1post.yaml
    remote TEXT NOT NULL,
    account TEXT NOT NULL,
    remote_workspace TEXT NOT NULL,
    mode TEXT NOT NULL,                     -- auto | manual
    branch TEXT,
    cursor INTEGER NOT NULL,
    seen INTEGER NOT NULL,
    view TEXT NOT NULL,
    chain TEXT NOT NULL,
    paused TEXT,
    synced_at INTEGER
) STRICT;

CREATE TABLE sync_base (
    workspace TEXT NOT NULL REFERENCES sync_link (workspace) ON DELETE CASCADE,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    parent TEXT,
    position INTEGER NOT NULL,
    digest BLOB NOT NULL,
    content TEXT NOT NULL,
    content_rev INTEGER NOT NULL,
    place_rev INTEGER NOT NULL,
    deleted INTEGER NOT NULL,
    path TEXT,                              -- finds the ID again while the file is broken
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_applying (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    before TEXT,                            -- JSON; NULL means the item did not exist
    result TEXT,
    base TEXT,
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_held (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    reason TEXT NOT NULL,                   -- broken | newer | notTaken
    remote TEXT NOT NULL,
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_outbox (
    workspace TEXT PRIMARY KEY,
    id TEXT NOT NULL,
    body TEXT NOT NULL
) STRICT;

CREATE TABLE sync_question (
    workspace TEXT NOT NULL,
    id TEXT NOT NULL,
    item TEXT NOT NULL,
    body TEXT NOT NULL,
    seq INTEGER NOT NULL,
    settled INTEGER NOT NULL,
    settled_on INTEGER,
    unsent INTEGER NOT NULL,
    own INTEGER NOT NULL,
    PRIMARY KEY (workspace, id)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_refused (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    why TEXT NOT NULL,                      -- denied | invalid | undo | taken
    content TEXT,
    parent TEXT,
    PRIMARY KEY (workspace, item, why)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_log (                     -- what syncing did, for the user to review
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    what TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    by TEXT NOT NULL
) STRICT;
CREATE INDEX sync_log_by_workspace ON sync_log (workspace, id DESC);
