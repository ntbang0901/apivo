CREATE TABLE run(
  id TEXT PRIMARY KEY, team TEXT NOT NULL, owner TEXT NOT NULL, workspace TEXT NOT NULL, root TEXT NOT NULL,
  kind TEXT NOT NULL, state TEXT NOT NULL,     -- waiting | running | done | failed | interrupted | missed | killed | blocked
  due_at INTEGER, runner TEXT, lease_until INTEGER, at_seq INTEGER, started_at INTEGER, ended_at INTEGER,
  reason TEXT, detail TEXT NOT NULL) STRICT;
CREATE UNIQUE INDEX run_due ON run(workspace, root, due_at) WHERE due_at IS NOT NULL;
CREATE TABLE usage(team TEXT NOT NULL, meter TEXT NOT NULL, day INTEGER NOT NULL, count INTEGER NOT NULL,
  PRIMARY KEY(team, meter, day)) STRICT, WITHOUT ROWID;
