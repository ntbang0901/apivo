-- Nơi nào có script được đọc cookie của máy khác, và được phép đọc máy nào.
CREATE TABLE cookie_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner, host)
);
-- Những script đã có lúc đồng ý cho máy đó. Script mới hay bị sửa ở ngoài app thì phải hỏi lại.
CREATE TABLE cookie_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, host, script)
);
