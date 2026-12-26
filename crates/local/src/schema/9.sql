-- Những bản đã lưu của từng phần tử, để xem lại và đưa về khi không có Git.
CREATE TABLE change (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    parent TEXT,
    action TEXT NOT NULL,
    -- Lúc bắt đầu và lúc lưu cuối của một loạt lần lưu được gộp.
    started_at INTEGER NOT NULL,
    at INTEGER NOT NULL,
    hash BLOB NOT NULL,
    -- Chữ của file, nén zlib.
    body BLOB NOT NULL
);
CREATE INDEX change_by_item ON change (workspace, item, id);
CREATE INDEX change_by_time ON change (workspace, at);
