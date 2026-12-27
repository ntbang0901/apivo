-- `pm.state` của mock viết bằng code, giữ qua các lần chạy trong app.
CREATE TABLE mock_state (
    workspace TEXT NOT NULL,
    mock TEXT NOT NULL,
    session TEXT NOT NULL,
    key TEXT NOT NULL,
    -- JSON, giá trị bí mật đã che.
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, mock, session, key)
) STRICT, WITHOUT ROWID;
-- State lúc lần chạy kết thúc, đã nén.
ALTER TABLE mock_run ADD COLUMN kept_state BLOB;
