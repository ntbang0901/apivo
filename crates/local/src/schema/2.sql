-- Name and address without accents, lowercased, for searching.
ALTER TABLE history ADD COLUMN folded TEXT NOT NULL DEFAULT '';
-- Folder or collection an unsaved request was in when sent.
ALTER TABLE history ADD COLUMN parent TEXT;
-- The intact request, encrypted. Only set when `request` was redacted.
ALTER TABLE history ADD COLUMN sealed BLOB;
-- Deleted but still undoable.
ALTER TABLE history ADD COLUMN removed_at INTEGER;

-- Covers every filter column, so searching long history does not read requests and reports.
CREATE INDEX history_by_filter ON history (workspace, id, method, status, kept, item, folded)
    WHERE removed_at IS NULL;
DROP INDEX history_by_item;
CREATE INDEX history_by_item ON history (item, id) WHERE item IS NOT NULL AND removed_at IS NULL;
CREATE INDEX history_removed ON history (removed_at) WHERE removed_at IS NOT NULL;
