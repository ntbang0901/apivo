-- Lần chạy của monitor nằm riêng: danh sách lần chạy, việc dọn bớt và thùng rác không đụng tới chúng.
ALTER TABLE run ADD COLUMN monitor TEXT;
ALTER TABLE run ADD COLUMN "trigger" TEXT;
ALTER TABLE run ADD COLUMN slot INTEGER;
CREATE INDEX run_by_monitor ON run (workspace, monitor, id) WHERE monitor IS NOT NULL;

-- Những gì máy này biết về một monitor. Chạy gì và khi nào thì nằm trong file của workspace.
CREATE TABLE monitor (
    workspace TEXT NOT NULL,
    monitor TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    -- Lượt trước mốc này không tính, vì lúc đó monitor chưa bật hoặc còn mang lịch khác.
    since INTEGER NOT NULL DEFAULT 0,
    -- Mốc giờ cuối đã nhận. Hai tiến trình không cùng chạy một lượt vì chỉ một bên đẩy được nó lên.
    handled INTEGER NOT NULL DEFAULT 0,
    -- Lịch đang theo, để biết file đã đổi lịch.
    schedule TEXT NOT NULL DEFAULT '',
    failures INTEGER NOT NULL DEFAULT 0,
    health TEXT NOT NULL DEFAULT 'unknown',
    removed_at INTEGER,
    -- Chữ và đường dẫn trong workspace của file đã xóa, để đưa về đúng chỗ.
    removed TEXT,
    removed_path TEXT,
    PRIMARY KEY (workspace, monitor)
) STRICT, WITHOUT ROWID;

-- Một lượt, kể cả lượt không chạy được. Giữ lâu hơn chi tiết của lần chạy.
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
    -- JSON `[[id, mã, mili giây, kết quả], …]`.
    items TEXT NOT NULL
) STRICT;
CREATE INDEX monitor_point_by_time ON monitor_point (workspace, monitor, at);
-- Lượt mới nhất được hỏi theo id ở mỗi lần đồng hồ dậy và mỗi dòng của danh sách.
CREATE INDEX monitor_point_by_id ON monitor_point (workspace, monitor, id);
