-- Searching sent addresses only needs this index. Table rows also carry the request and result, which
-- is too slow to read on every keystroke.
CREATE INDEX history_by_address ON history (workspace, method, url, item, at, folded)
    WHERE removed_at IS NULL;
