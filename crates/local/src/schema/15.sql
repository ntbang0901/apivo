-- `pm.state` of mocks written in code, kept between runs in the app.
CREATE TABLE mock_state (
    workspace TEXT NOT NULL,
    mock TEXT NOT NULL,
    session TEXT NOT NULL,
    key TEXT NOT NULL,
    -- JSON with secret values masked.
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, mock, session, key)
) STRICT, WITHOUT ROWID;
-- State when the run ended, compressed.
ALTER TABLE mock_run ADD COLUMN kept_state BLOB;
