-- File .env mà một environment lấy giá trị từ đó. stamp là dấu của file lúc đọc lần cuối, để biết file
-- có đổi không mà chưa cần đọc. Giá trị đã đọc nằm trong bảng secret, vì phần lớn là bí mật.
CREATE TABLE env_file (
    workspace TEXT NOT NULL,
    environment TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    PRIMARY KEY (workspace, environment)
) STRICT, WITHOUT ROWID;
