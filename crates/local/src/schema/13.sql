-- Which places have scripts allowed to read another host's cookies, and for which host.
CREATE TABLE cookie_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner, host)
);
-- Scripts present when the host was allowed. New or externally edited scripts must ask again.
CREATE TABLE cookie_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, host, script)
);
