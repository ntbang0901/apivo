CREATE TABLE agent_connection (             -- how far one agent may go in one workspace
    workspace TEXT NOT NULL,
    name TEXT NOT NULL,                     -- the name the agent gave itself
    program TEXT NOT NULL,                  -- what started it, for the user to recognise
    access TEXT NOT NULL,                   -- read | ask | edit
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE agent_reach (                  -- addresses the user has sent to; written only for the user
    workspace TEXT NOT NULL,
    secret TEXT NOT NULL,                   -- variable or vault item; empty means the address alone
    origin TEXT NOT NULL,                   -- scheme://host:port
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, secret, origin)
) STRICT, WITHOUT ROWID;

CREATE TABLE agent_script (                 -- scripts the user has run, and those an agent wrote
    workspace TEXT NOT NULL,
    hash BLOB NOT NULL,
    reviewed INTEGER NOT NULL,
    item TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, hash)
) STRICT, WITHOUT ROWID;

CREATE TABLE agent_turn (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    session TEXT NOT NULL,
    by TEXT NOT NULL,
    program TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    last_at INTEGER NOT NULL,
    undone_at INTEGER
) STRICT;
CREATE INDEX agent_turn_by_workspace ON agent_turn (workspace, id DESC);

CREATE TABLE agent_step (                   -- written before the change, marked done after it
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    turn INTEGER NOT NULL REFERENCES agent_turn (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,                     -- edit | create | delete | move | variable | setting | send
    item TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,                   -- JSON: what was there before and after
    done INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL DEFAULT ''          -- '' | undone | conflict | kept
) STRICT;
CREATE INDEX agent_step_by_turn ON agent_step (turn, id);
