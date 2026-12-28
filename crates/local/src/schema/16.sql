-- A connection to an external secret store. config is non-secret JSON; sealed holds the sign-in key
-- and session the signed-in session, both encrypted with the vault key.
CREATE TABLE vault_store (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    config TEXT NOT NULL,
    sealed BLOB,
    session BLOB,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
) STRICT;
CREATE UNIQUE INDEX vault_store_by_name ON vault_store (name) WHERE removed_at IS NULL;

-- An item read from an external store points at a connection and a place in it; no value is kept.
ALTER TABLE vault_item ADD COLUMN store TEXT;
ALTER TABLE vault_item ADD COLUMN place TEXT;
