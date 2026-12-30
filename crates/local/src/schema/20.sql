-- Daily copies of a server's backup that this machine keeps.
CREATE TABLE backup_pull (
    remote TEXT PRIMARY KEY REFERENCES remote (id) ON DELETE CASCADE,
    folder TEXT NOT NULL,
    keep INTEGER NOT NULL,
    key_id TEXT NOT NULL,            -- the server's key made for this, to revoke it again
    sealed BLOB NOT NULL,            -- its token
    files TEXT NOT NULL,             -- JSON array of the names written here, oldest first
    tried_at INTEGER,
    done_at INTEGER,
    error TEXT,
    stopped INTEGER NOT NULL         -- the server refuses the key, so there is nothing to retry
) STRICT;
