-- Token đã lấy. Chỉ phần đọc được nằm ở đây; giá trị nằm trong bảng secret, chủ là tokens/<workspace>.
CREATE TABLE token (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    -- Dấu vân tay của cách lấy. Các token cùng dấu là của nhiều tài khoản, chỉ một cái được dùng.
    config TEXT NOT NULL,
    active INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    info TEXT NOT NULL
) STRICT;
CREATE INDEX token_by_config ON token (workspace, config);
