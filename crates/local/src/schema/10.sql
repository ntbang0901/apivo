CREATE TABLE mock_run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    -- 'mock', hoặc loại server giả khác.
    kind TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    -- 'app', 'cli', hoặc 'run' khi mock chỉ sống trong một lần chạy collection.
    source TEXT NOT NULL,
    at INTEGER NOT NULL,
    ended_at INTEGER,
    state TEXT NOT NULL,
    port INTEGER NOT NULL,
    counts TEXT NOT NULL,
    removed_at INTEGER
) STRICT;
CREATE INDEX mock_run_by_owner ON mock_run (workspace, owner, id DESC);

CREATE TABLE mock_call (
    run INTEGER NOT NULL REFERENCES mock_run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    -- Thành viên của một mô phỏng nhiều dịch vụ.
    member TEXT,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status INTEGER NOT NULL,
    row TEXT NOT NULL,
    -- Phần nặng, đã nén.
    detail BLOB
) STRICT;
CREATE UNIQUE INDEX mock_call_by_seq ON mock_call (run, seq);
