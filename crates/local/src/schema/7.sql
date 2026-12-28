-- Local values, encrypted. value holds plain text only in old rows not yet converted.
ALTER TABLE local_value ADD COLUMN sealed BLOB;

-- Wrapped copies of one vault key. kind is 'app', 'password' or 'recovery'; lock says how to derive the
-- wrapping key from typed text, as JSON, empty for 'app'.
CREATE TABLE vault_key (
    kind TEXT PRIMARY KEY,
    sealed BLOB NOT NULL,
    lock TEXT
) STRICT, WITHOUT ROWID;

-- An empty sealed means the item has no value, for example after a vault reset.
CREATE TABLE vault_item (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    sealed BLOB,
    note TEXT NOT NULL,
    domains TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    used_at INTEGER,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX vault_item_by_name ON vault_item (name) WHERE removed_at IS NULL;

-- Places whose scripts may read the vault without asking. owner is a collection or standalone request ID.
CREATE TABLE vault_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner)
) STRICT, WITHOUT ROWID;

-- Hashes of the scripts the user approved. A changed script must ask again.
CREATE TABLE vault_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, script)
) STRICT, WITHOUT ROWID;
