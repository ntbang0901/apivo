-- ID written in the workspace file. A copied directory or a git worktree shares that ID, so each
-- directory also has its own `id` on this machine. Empty means the same as `id`.
ALTER TABLE workspace ADD COLUMN manifest TEXT NOT NULL DEFAULT '';
ALTER TABLE workspace ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
ALTER TABLE workspace ADD COLUMN archived_at INTEGER;
-- 0 means removed from the list. The row stays so reopening restores stars, colour and data.
ALTER TABLE workspace ADD COLUMN listed INTEGER NOT NULL DEFAULT 1;
-- Colour used only on this machine, as JSON. Empty follows the colour in the file.
ALTER TABLE workspace ADD COLUMN look TEXT;