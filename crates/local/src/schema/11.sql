-- Secret scan results. No column holds a value: only a hash salted per machine and a masked copy.
CREATE TABLE scan_value (
    -- Hash of the value. Short values can be guessed from a hash, so their location is used instead.
    key TEXT PRIMARY KEY,
    -- new, stored, revoked, accepted, ignored
    status TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    rule TEXT NOT NULL,
    label TEXT NOT NULL,
    confidence TEXT NOT NULL,
    masked TEXT NOT NULL,
    -- Seen in Git history, so removing it from files is not enough.
    committed INTEGER NOT NULL DEFAULT 0,
    first_seen INTEGER NOT NULL,
    last_seen INTEGER NOT NULL
);

CREATE TABLE scan_place (
    workspace TEXT NOT NULL,
    value TEXT NOT NULL,
    item TEXT NOT NULL,
    pointer TEXT NOT NULL,
    start INTEGER NOT NULL,
    stop INTEGER NOT NULL,
    -- Item name, with anything that looks secret masked.
    name TEXT NOT NULL,
    field TEXT NOT NULL,
    -- Listed in the workspace's ignore list.
    ignored INTEGER NOT NULL,
    PRIMARY KEY (workspace, item, pointer, start)
);
CREATE INDEX scan_place_by_value ON scan_place (value);

-- The latest scan of each whole workspace.
CREATE TABLE scan_run (
    workspace TEXT PRIMARY KEY,
    at INTEGER NOT NULL,
    items INTEGER NOT NULL,
    places INTEGER NOT NULL
);
