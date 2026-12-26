-- Giá trị riêng của máy, đã mã hóa. value chỉ còn chữ ở những dòng cũ chưa đổi được.
ALTER TABLE local_value ADD COLUMN sealed BLOB;

-- Các bản bọc của cùng một khóa két. kind là 'app', 'password' hoặc 'recovery'; lock là cách dựng
-- khóa bọc từ chữ người dùng gõ, dạng JSON, trống với 'app'.
CREATE TABLE vault_key (
    kind TEXT PRIMARY KEY,
    sealed BLOB NOT NULL,
    lock TEXT
) STRICT, WITHOUT ROWID;

-- sealed trống là mục chưa có giá trị, ví dụ sau khi đặt lại két.
CREATE TABLE vault_item (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    sealed BLOB,
    note TEXT NOT NULL,
    domains TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    used_at INTEGER,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX vault_item_by_name ON vault_item (name) WHERE removed_at IS NULL;

-- Nơi có script được đọc két mà không phải hỏi. owner là ID collection, hoặc ID request đứng riêng.
CREATE TABLE vault_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner)
) STRICT, WITHOUT ROWID;

-- Mã băm của những script người dùng đã đồng ý. Script khác đi thì phải hỏi lại.
CREATE TABLE vault_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, script)
) STRICT, WITHOUT ROWID;
