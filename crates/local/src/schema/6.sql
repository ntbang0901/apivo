-- Obtained tokens. Only the readable part is here; values are in secret, owned by tokens/<workspace>.
CREATE TABLE token (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    -- Fingerprint of how it was obtained. Tokens sharing one are several accounts; one is in use.
    config TEXT NOT NULL,
    active INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    info TEXT NOT NULL
) STRICT;
CREATE INDEX token_by_config ON token (workspace, config);