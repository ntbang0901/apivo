-- Monitor runs are kept apart: the run list, cleanup and trash do not touch them.
ALTER TABLE run ADD COLUMN monitor TEXT;
ALTER TABLE run ADD COLUMN "trigger" TEXT;
ALTER TABLE run ADD COLUMN slot INTEGER;
CREATE INDEX run_by_monitor ON run (workspace, monitor, id) WHERE monitor IS NOT NULL;

-- What this machine knows about a monitor. What it runs and when is in the workspace file.
CREATE TABLE monitor (
    workspace TEXT NOT NULL,
    monitor TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    -- Times before this do not count: the monitor was off or had another schedule.
    since INTEGER NOT NULL DEFAULT 0,
    -- Last time slot claimed. Only one of two processes can raise it, so a run happens once.
    handled INTEGER NOT NULL DEFAULT 0,
    -- Schedule being followed, to notice when the file changes it.
    schedule TEXT NOT NULL DEFAULT '',
    failures INTEGER NOT NULL DEFAULT 0,
    health TEXT NOT NULL DEFAULT 'unknown',
    removed_at INTEGER,
    -- Text and workspace path of the deleted file, to put it back.
    removed TEXT,
    removed_path TEXT,
    PRIMARY KEY (workspace, monitor)
) STRICT, WITHOUT ROWID;

-- One run, including those that could not start. Outlives the run details.
CREATE TABLE monitor_point (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    monitor TEXT NOT NULL,
    run INTEGER,
    at INTEGER NOT NULL,
    slot INTEGER,
    "trigger" TEXT NOT NULL,
    outcome TEXT NOT NULL,
    note TEXT NOT NULL,
    elapsed INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    bad INTEGER NOT NULL,
    tests INTEGER NOT NULL,
    tests_failed INTEGER NOT NULL,
    average INTEGER,
    -- JSON `[[id, status, milliseconds, outcome], …]`.
    items TEXT NOT NULL
) STRICT;
CREATE INDEX monitor_point_by_time ON monitor_point (workspace, monitor, at);
-- The latest run is looked up by id on every timer wake and for every list row.
CREATE INDEX monitor_point_by_id ON monitor_point (workspace, monitor, id);
