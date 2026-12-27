-- Kết quả quét bí mật. Không cột nào giữ giá trị: chỉ mã băm có muối của máy này và bản đã che.
CREATE TABLE scan_value (
    -- Mã băm của giá trị. Giá trị quá ngắn dò ngược được từ mã băm, nên dùng chỗ nó đứng.
    key TEXT PRIMARY KEY,
    -- new, stored, revoked, accepted, ignored
    status TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    rule TEXT NOT NULL,
    label TEXT NOT NULL,
    confidence TEXT NOT NULL,
    masked TEXT NOT NULL,
    -- Từng thấy trong lịch sử Git, nên gỡ khỏi file là chưa đủ.
    committed INTEGER NOT NULL DEFAULT 0,
    first_seen INTEGER NOT NULL,
    last_seen INTEGER NOT NULL
);

CREATE TABLE scan_place (
    workspace TEXT NOT NULL,
    value TEXT NOT NULL,
    item TEXT NOT NULL,
    pointer TEXT NOT NULL,
    start INTEGER NOT NULL,
    stop INTEGER NOT NULL,
    -- Tên phần tử, đã che những gì giống bí mật.
    name TEXT NOT NULL,
    field TEXT NOT NULL,
    -- Nằm trong danh sách bỏ qua của workspace.
    ignored INTEGER NOT NULL,
    PRIMARY KEY (workspace, item, pointer, start)
);
CREATE INDEX scan_place_by_value ON scan_place (value);

-- Lần quét cả workspace gần nhất.
CREATE TABLE scan_run (
    workspace TEXT PRIMARY KEY,
    at INTEGER NOT NULL,
    items INTEGER NOT NULL,
    places INTEGER NOT NULL
);
