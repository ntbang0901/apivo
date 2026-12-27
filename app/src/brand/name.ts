/**
 * Tên app ở mọi chỗ người dùng nhìn thấy trong giao diện. Tên crate, lệnh, link, thư mục dữ liệu và đuôi
 * file là chuyện khác: phần ruột còn dùng tên cũ, đổi ở đây là người dùng chép lệnh không chạy được.
 * `tauri.conf.json` và `APP_NAME` của `s1post-core` phải khớp, có test giữ. Trong câu trên màn hình thì
 * viết `{app}`, `{cli}`, `{manifest}`, `{scanList}`, `t()` tự điền.
 */
export const APP_NAME = 'apivo';

/** App còn đang thử. Bỏ chữ này và những chỗ dùng nó khi ra bản chính thức. */
export const STAGE = 'beta';

/** Số bản như người dùng đọc, ví dụ `0.2.2 beta`. */
export const shownVersion = (version: string): string => version && `${version} ${STAGE}`;

/** Lệnh gõ trong terminal. */
export const COMMAND = 's1post';

/** Đầu của link chỉ tới một phần tử, ví dụ `s1post://open?…`. */
export const LINK_SCHEME = 's1post';

/** File đánh dấu một thư mục là workspace. */
export const MANIFEST = 's1post.yaml';

/** File giữ danh sách giá trị được bỏ qua khi quét bí mật. */
export const SCAN_LIST = '.s1post-scan';

/** Biến môi trường mang mật khẩu két cho dòng lệnh. */
export const VAULT_PASSWORD_VARIABLE = 'S1POST_VAULT_PASSWORD';

/** Trang liệt kê mọi bản phát hành. */
export const RELEASES_PAGE = 'https://github.com/ntbang0901/apivo/releases';
