/**
 * Tên app ở mọi chỗ người dùng nhìn thấy trong giao diện. Tên crate, thư mục dữ liệu và đuôi file là
 * chuyện khác, không đổi theo file này. Trong câu trên màn hình thì viết `{app}`, `{cli}`, `{manifest}`,
 * `t()` tự điền.
 */
export const APP_NAME = 's1post';

/** Lệnh gõ trong terminal. */
export const COMMAND = 's1post';

/** Đầu của link chỉ tới một phần tử, ví dụ `s1post://open?…`. */
export const LINK_SCHEME = 's1post';

/** File đánh dấu một thư mục là workspace. */
export const MANIFEST = 's1post.yaml';

/** Biến môi trường mang mật khẩu két cho dòng lệnh. */
export const VAULT_PASSWORD_VARIABLE = 'S1POST_VAULT_PASSWORD';
