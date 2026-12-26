-- Tên và địa chỉ đã bỏ dấu, viết thường, để tìm.
ALTER TABLE history ADD COLUMN folded TEXT NOT NULL DEFAULT '';
-- Folder hoặc collection mà request chưa lưu nằm trong đó lúc gửi.
ALTER TABLE history ADD COLUMN parent TEXT;
-- Request nguyên vẹn, đã mã hóa. Chỉ có khi `request` đã bị che bớt.
ALTER TABLE history ADD COLUMN sealed BLOB;
-- Đã xóa nhưng còn hoàn tác được.
ALTER TABLE history ADD COLUMN removed_at INTEGER;

-- Có đủ mọi cột dùng để lọc, nên tìm trong lịch sử dài không phải đọc tới các request và report.
CREATE INDEX history_by_filter ON history (workspace, id, method, status, kept, item, folded)
    WHERE removed_at IS NULL;
DROP INDEX history_by_item;
CREATE INDEX history_by_item ON history (item, id) WHERE item IS NOT NULL AND removed_at IS NULL;
CREATE INDEX history_removed ON history (removed_at) WHERE removed_at IS NOT NULL;
