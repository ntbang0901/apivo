-- Định nghĩa protobuf đã hỏi server hay tải từ link, để mở lại request vẫn có danh sách method.
CREATE TABLE grpc_schema (
    workspace TEXT NOT NULL,
    -- SHA-256 của địa chỉ server hay của link, nên không token nào nằm ở đây.
    key TEXT NOT NULL,
    -- `FileDescriptorSet` nén gzip.
    descriptor BLOB NOT NULL,
    fetched_at INTEGER NOT NULL,
    opened_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;
