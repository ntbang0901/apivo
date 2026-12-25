-- ID ghi trong file của workspace. Chép tay một thư mục, hay dùng git worktree, thì hai thư mục có
-- cùng ID đó, nên mỗi thư mục còn có `id` riêng trên máy này. Trống nghĩa là trùng với `id`.
ALTER TABLE workspace ADD COLUMN manifest TEXT NOT NULL DEFAULT '';
ALTER TABLE workspace ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
ALTER TABLE workspace ADD COLUMN archived_at INTEGER;
-- Màu riêng chỉ dùng trên máy này, dạng JSON. Trống là theo màu trong file.
ALTER TABLE workspace ADD COLUMN look TEXT;
