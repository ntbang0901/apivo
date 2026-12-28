-- Organizations and people. Every kind of caller is an account.
CREATE TABLE org(id TEXT PRIMARY KEY, name TEXT NOT NULL) STRICT;
CREATE TABLE team(
  id TEXT PRIMARY KEY, org TEXT REFERENCES org(id), name TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'open',          -- open | frozen
  policy TEXT NOT NULL DEFAULT '{}') STRICT;   -- JSON; it only takes rights away, never adds them
CREATE TABLE account(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL,     -- person | service | robot | link | guest
  team TEXT REFERENCES team(id), owner TEXT, login TEXT UNIQUE, email TEXT, name TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'active',        -- active | locked | removed
  created_at INTEGER NOT NULL, expires_at INTEGER) STRICT;
CREATE TABLE crowd(id TEXT PRIMARY KEY, team TEXT NOT NULL REFERENCES team(id), name TEXT NOT NULL) STRICT;
CREATE TABLE crowd_member(
  crowd TEXT NOT NULL REFERENCES crowd(id), account TEXT NOT NULL REFERENCES account(id),
  manages INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(crowd, account)) STRICT, WITHOUT ROWID;
CREATE TABLE role_grant(
  id INTEGER PRIMARY KEY, holder TEXT NOT NULL, -- account or crowd
  scope TEXT NOT NULL,                          -- server | org | team | workspace | root
  place TEXT NOT NULL DEFAULT '', root TEXT NOT NULL DEFAULT '', role TEXT NOT NULL,
  party TEXT, owner TEXT NOT NULL, at INTEGER NOT NULL, expires_at INTEGER,
  UNIQUE(holder, scope, place, root, role)) STRICT;
CREATE INDEX role_grant_place ON role_grant(scope, place, root);

-- Sign-in. The raw token is never stored.
CREATE TABLE credential(
  id TEXT PRIMARY KEY, account TEXT NOT NULL REFERENCES account(id),
  kind TEXT NOT NULL,                          -- session | short | key | reset | runner | invite | scim | oauth
  name TEXT NOT NULL, client TEXT,             -- app | cli | web, only for sessions
  team TEXT, owner TEXT NOT NULL, hash BLOB NOT NULL UNIQUE, hint TEXT NOT NULL,
  limits TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL, fresh_at INTEGER, used_at INTEGER, used_ip TEXT,
  expires_at INTEGER, off_at INTEGER, revoked_at INTEGER) STRICT;
CREATE INDEX credential_account ON credential(account, kind);
CREATE TABLE password(account TEXT PRIMARY KEY REFERENCES account(id), phc TEXT NOT NULL, changed_at INTEGER NOT NULL) STRICT;
CREATE TABLE second_factor(
  account TEXT NOT NULL REFERENCES account(id), kind TEXT NOT NULL,  -- totp | recovery
  id INTEGER NOT NULL, sealed BLOB NOT NULL, last_step INTEGER, on_at INTEGER, used_at INTEGER,
  PRIMARY KEY(account, kind, id)) STRICT, WITHOUT ROWID;

-- The sequence number shared by the whole server, and its epochs.
CREATE TABLE meta(
  one INTEGER PRIMARY KEY CHECK(one = 1), server TEXT NOT NULL,
  seq INTEGER NOT NULL, floor INTEGER NOT NULL) STRICT;
CREATE TABLE day(day INTEGER PRIMARY KEY, seq INTEGER NOT NULL) STRICT;  -- first sequence number of each day, to find the cleanup mark
CREATE TABLE epoch(number INTEGER PRIMARY KEY, id TEXT NOT NULL, seq INTEGER NOT NULL, at INTEGER NOT NULL) STRICT;

-- Content.
CREATE TABLE workspace(
  id TEXT PRIMARY KEY, team TEXT NOT NULL REFERENCES team(id), owner TEXT NOT NULL, name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'internal',       -- internal | partner | public
  audience TEXT NOT NULL DEFAULT 'invited',    -- invited | team
  team_role TEXT NOT NULL DEFAULT 'viewer',
  created_at INTEGER NOT NULL, removed_at INTEGER, UNIQUE(id, team)) STRICT;
CREATE TABLE blob(hash TEXT PRIMARY KEY, size INTEGER NOT NULL, data BLOB, at INTEGER NOT NULL) STRICT; -- NULL data means it is in a file
CREATE TABLE item(
  workspace TEXT NOT NULL, id TEXT NOT NULL, team TEXT NOT NULL, owner TEXT NOT NULL,
  kind TEXT NOT NULL, root TEXT NOT NULL, parent TEXT, position INTEGER NOT NULL,
  blob TEXT NOT NULL REFERENCES blob(hash), content_rev INTEGER NOT NULL, place_rev INTEGER NOT NULL,
  seq INTEGER NOT NULL, deleted INTEGER NOT NULL, changed_by TEXT NOT NULL, changed_at INTEGER NOT NULL,
  PRIMARY KEY(workspace, id),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX item_seq ON item(workspace, seq);
CREATE INDEX item_parent ON item(workspace, parent) WHERE deleted = 0;
CREATE INDEX item_blob ON item(blob);
CREATE TABLE item_version(
  workspace TEXT NOT NULL, seq INTEGER NOT NULL, item TEXT NOT NULL, team TEXT NOT NULL,
  kind TEXT NOT NULL, root TEXT NOT NULL, parent TEXT, position INTEGER NOT NULL,
  blob TEXT NOT NULL REFERENCES blob(hash), content_rev INTEGER NOT NULL, place_rev INTEGER NOT NULL,
  deleted INTEGER NOT NULL, changed_by TEXT NOT NULL, credential TEXT, at INTEGER NOT NULL,
  PRIMARY KEY(workspace, seq),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;
CREATE INDEX item_version_item ON item_version(workspace, item, seq);
CREATE INDEX item_version_blob ON item_version(blob);
CREATE TABLE version_pin(                      -- an old version something else points to is not cleaned up
  workspace TEXT NOT NULL, seq INTEGER NOT NULL, why TEXT NOT NULL,
  PRIMARY KEY(workspace, seq, why)) STRICT, WITHOUT ROWID;
CREATE TABLE item_left(                        -- items that were once under this root and then left
  workspace TEXT NOT NULL, item TEXT NOT NULL, root TEXT NOT NULL, seq INTEGER NOT NULL,
  PRIMARY KEY(workspace, item, root)) STRICT, WITHOUT ROWID;
CREATE INDEX item_left_seq ON item_left(workspace, seq);
CREATE TABLE push(
  workspace TEXT NOT NULL, account TEXT NOT NULL, id TEXT NOT NULL, team TEXT NOT NULL,
  answer TEXT NOT NULL, seq INTEGER NOT NULL, PRIMARY KEY(workspace, account, id),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;
CREATE TABLE question(
  workspace TEXT NOT NULL, id TEXT NOT NULL, team TEXT NOT NULL, owner TEXT NOT NULL, item TEXT NOT NULL,
  fields TEXT NOT NULL, mine TEXT NOT NULL, theirs TEXT NOT NULL, seq INTEGER NOT NULL,
  settled_by TEXT, settled_at INTEGER, PRIMARY KEY(workspace, id),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;
CREATE INDEX question_seq ON question(workspace, seq);
CREATE INDEX question_item ON question(workspace, item);
CREATE TABLE blob_use(                         -- who may read a large file is asked here, not by hash
  hash TEXT NOT NULL REFERENCES blob(hash), workspace TEXT NOT NULL, root TEXT NOT NULL,
  team TEXT NOT NULL, owner TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(hash, workspace, root),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;

-- Keys and secrets. The server only holds wrapped copies.
CREATE TABLE public_key(
  account TEXT NOT NULL, id TEXT NOT NULL, key BLOB NOT NULL, at INTEGER NOT NULL, retired_at INTEGER,
  PRIMARY KEY(account, id)) STRICT, WITHOUT ROWID;
CREATE TABLE key_box(                          -- an account's key, wrapped for a recovery code or for one machine
  account TEXT NOT NULL, key TEXT NOT NULL, recipient_kind TEXT NOT NULL, recipient TEXT NOT NULL,
  sealed BLOB NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(account, key, recipient_kind, recipient)) STRICT, WITHOUT ROWID;
CREATE TABLE private_doc(                      -- vault and private values: one person's, only that person can open them
  account TEXT NOT NULL, workspace TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, tag BLOB NOT NULL,
  sealed BLOB, rev INTEGER NOT NULL, seq INTEGER NOT NULL, deleted INTEGER NOT NULL,
  PRIMARY KEY(account, workspace, kind, tag)) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX private_doc_seq ON private_doc(account, seq);
CREATE TABLE secret(                           -- secrets handed to the server or to someone else
  workspace TEXT NOT NULL, id TEXT NOT NULL, version INTEGER NOT NULL, team TEXT NOT NULL, owner TEXT NOT NULL,
  sealed BLOB NOT NULL, hosts TEXT NOT NULL, needs_change INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL,
  PRIMARY KEY(workspace, id, version),
  FOREIGN KEY(workspace, team) REFERENCES workspace(id, team) ON UPDATE CASCADE) STRICT, WITHOUT ROWID;
CREATE TABLE secret_box(
  workspace TEXT NOT NULL, secret TEXT NOT NULL, version INTEGER NOT NULL,
  recipient_kind TEXT NOT NULL,                -- server | account | team
  recipient TEXT NOT NULL, sealed BLOB NOT NULL,
  PRIMARY KEY(workspace, secret, version, recipient_kind, recipient)) STRICT, WITHOUT ROWID;

-- The append-only audit log. Settings that can be changed in the app.
CREATE TABLE audit(
  seq INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, team TEXT, actor TEXT, credential TEXT, ip TEXT,
  act TEXT NOT NULL, place TEXT NOT NULL, allowed INTEGER NOT NULL, times INTEGER NOT NULL DEFAULT 1, detail TEXT NOT NULL) STRICT;
CREATE INDEX audit_at ON audit(at);
CREATE INDEX audit_actor ON audit(actor, seq);
CREATE TABLE setting(key TEXT PRIMARY KEY, value TEXT NOT NULL, by TEXT, at INTEGER NOT NULL) STRICT;
