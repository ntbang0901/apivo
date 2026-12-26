-- Chưa bản nào ghi vào hai bảng này.
DROP TABLE run_item;
DROP TABLE run;

CREATE TABLE run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    -- ID của những gì được chạy, dạng JSON.
    targets TEXT NOT NULL,
    environment TEXT,
    environment_name TEXT NOT NULL,
    -- 'app', hoặc nơi sinh ra file kết quả được nhập vào.
    source TEXT NOT NULL,
    state TEXT NOT NULL,
    elapsed REAL NOT NULL DEFAULT 0,
    config TEXT NOT NULL,
    -- Các request có mặt trong lần chạy, dạng JSON.
    items TEXT NOT NULL,
    counts TEXT NOT NULL,
    -- Trống khi lần chạy chưa kết thúc, hoặc bị ngắt giữa chừng.
    summary TEXT,
    removed_at INTEGER
) STRICT;
CREATE INDEX run_by_time ON run (workspace, id DESC);

-- Phần nhẹ, đủ để hiện một dòng trong danh sách.
CREATE TABLE run_item (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    row TEXT NOT NULL,
    PRIMARY KEY (run, seq)
) STRICT, WITHOUT ROWID;

-- Phần nặng, chỉ đọc khi mở một request ra xem. Đã nén.
CREATE TABLE run_detail (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    detail BLOB NOT NULL,
    body BLOB,
    PRIMARY KEY (run, seq)
) STRICT;
