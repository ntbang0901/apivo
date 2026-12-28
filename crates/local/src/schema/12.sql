-- Protobuf definitions fetched from a server or link, so reopening a request still lists its methods.
CREATE TABLE grpc_schema (
    workspace TEXT NOT NULL,
    -- SHA-256 of the server address or link, so no token is stored here.
    key TEXT NOT NULL,
    -- Gzipped `FileDescriptorSet`.
    descriptor BLOB NOT NULL,
    fetched_at INTEGER NOT NULL,
    opened_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;
