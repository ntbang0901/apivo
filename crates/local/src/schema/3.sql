-- Tìm địa chỉ đã gửi chỉ cần đọc chỉ mục này. Mỗi dòng của bảng còn mang cả request và kết quả, đọc
-- qua hết thì quá chậm cho mỗi lần gõ phím.
CREATE INDEX history_by_address ON history (workspace, method, url, item, at, folded)
    WHERE removed_at IS NULL;
