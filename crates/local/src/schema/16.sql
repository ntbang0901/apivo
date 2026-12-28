-- Kết nối tới một kho bí mật ngoài. config là JSON không bí mật; sealed là khóa đăng nhập, session là
-- phiên đăng nhập, cả hai mã hóa bằng khóa két.
CREATE TABLE vault_store (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    config TEXT NOT NULL,
    sealed BLOB,
    session BLOB,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
) STRICT;
CREATE UNIQUE INDEX vault_store_by_name ON vault_store (name) WHERE removed_at IS NULL;

-- Mục lấy từ kho ngoài: trỏ tới kết nối và chỗ trong kho, còn giá trị thì không giữ.
ALTER TABLE vault_item ADD COLUMN store TEXT;
ALTER TABLE vault_item ADD COLUMN place TEXT;
