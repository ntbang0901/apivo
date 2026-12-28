-- The .env file an environment takes values from. stamp marks the file at the last read, to tell
-- whether it changed without reading it. Values read live in secret, since most of them are.
CREATE TABLE env_file (
    workspace TEXT NOT NULL,
    environment TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    PRIMARY KEY (workspace, environment)
) STRICT, WITHOUT ROWID;