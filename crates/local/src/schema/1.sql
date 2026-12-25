CREATE TABLE workspace (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    opened_at INTEGER NOT NULL
) STRICT;

-- Trạng thái giao diện và cài đặt, giá trị là JSON. workspace trống là của cả app.
CREATE TABLE state (
    workspace TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;

-- Giá trị riêng của máy này cho một biến. scope là ID của environment, collection, hoặc 'globals'.
-- value trống nghĩa là script đã xóa biến; file của workspace không bị sửa theo.
CREATE TABLE local_value (
    workspace TEXT NOT NULL,
    scope TEXT NOT NULL,
    name TEXT NOT NULL,
    value TEXT,
    PRIMARY KEY (workspace, scope, name)
) STRICT, WITHOUT ROWID;

-- Giá trị đã mã hóa. owner cho biết ai dùng: một scope của biến, vault, hay token OAuth.
CREATE TABLE secret (
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,
    info TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (owner, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE cookie_jar (
    workspace TEXT PRIMARY KEY,
    cookies TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE history (
    id INTEGER PRIMARY KEY,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- ID của request đã lưu, trống khi gửi từ tab chưa lưu.
    item TEXT,
    name TEXT NOT NULL,
    method TEXT NOT NULL,
    url TEXT NOT NULL,
    status INTEGER,
    elapsed REAL,
    size INTEGER,
    error TEXT,
    source TEXT NOT NULL,
    kept INTEGER NOT NULL DEFAULT 0,
    request TEXT NOT NULL,
    report TEXT NOT NULL
) STRICT;
CREATE INDEX history_by_time ON history (workspace, at DESC, id DESC);
CREATE INDEX history_by_item ON history (item, at DESC) WHERE item IS NOT NULL;

-- Tách riêng để liệt kê lịch sử không phải đọc qua các response lớn.
CREATE TABLE history_body (
    history INTEGER PRIMARY KEY REFERENCES history (id) ON DELETE CASCADE,
    body BLOB NOT NULL
) STRICT;

CREATE TABLE run (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- ID của collection hoặc folder được chạy.
    target TEXT NOT NULL,
    name TEXT NOT NULL,
    environment TEXT,
    source TEXT NOT NULL,
    config TEXT NOT NULL,
    summary TEXT NOT NULL
) STRICT;
CREATE INDEX run_by_time ON run (workspace, at DESC);
CREATE INDEX run_by_target ON run (target, at DESC);

CREATE TABLE run_item (
    run TEXT NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    iteration INTEGER NOT NULL,
    item TEXT NOT NULL,
    failed INTEGER NOT NULL,
    report TEXT NOT NULL,
    body BLOB,
    PRIMARY KEY (run, seq)
) STRICT;

CREATE TABLE trash (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Thông tin để đưa về chỗ cũ, dạng JSON.
    origin TEXT NOT NULL
) STRICT;
CREATE INDEX trash_by_time ON trash (workspace, removed_at DESC);

-- Tab đang sửa dở, để tắt app đột ngột cũng không mất chữ đã gõ.
CREATE TABLE draft (
    workspace TEXT NOT NULL,
    id TEXT NOT NULL,
    draft TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, id)
) STRICT, WITHOUT ROWID;
