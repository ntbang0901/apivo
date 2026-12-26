import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Gửi trong': 'Send in',
  'Gửi trong, dòng {row}': 'Send in, row {row}',
  'Đăng nhập trên trình duyệt. Nên dùng khi có thể.': 'Sign in with the browser. Recommended.',
  'Đăng nhập trên trình duyệt, cho ứng dụng có client secret.':
    'Sign in with the browser, for apps with a client secret.',
  'Token của chính ứng dụng, không cần ai đăng nhập.': "The app's own token, nobody signs in.",
  'Gửi thẳng tên đăng nhập và mật khẩu.': 'Sends the username and password directly.',
  'Nhập một mã ngắn trên điện thoại hoặc máy khác.':
    'Enter a short code on a phone or another computer.',
  'Kiểu cũ, chỉ dùng khi server không có kiểu nào khác.':
    'Legacy, only when the server offers nothing else.',
  'Dán token có sẵn': 'Paste an existing token',
  'App không tự lấy hay làm mới token.': "The app won't get or refresh tokens.",
  'Không lấy token khác khi server trả 401': "Don't get another token when the server answers 401",
  'Lấy access token từ máy chủ đăng nhập rồi gửi kèm request.':
    'Gets an access token from an authorization server and sends it with the request.',
  'Cách lấy token': 'Grant type',
  'Địa chỉ đăng nhập': 'Auth URL',
  'Địa chỉ xin mã thiết bị': 'Device authorization URL',
  'Địa chỉ lấy token': 'Access token URL',
  'Khai đúng địa chỉ này ở trang quản lý của nhà cung cấp. Để trống thì app tự chọn cổng.':
    "Register exactly this address in your provider's console. Leave empty to let the app choose a port.",
  'Tên token': 'Token name',
  'Gửi client secret': 'Client authentication',
  'Trong header Authorization': 'In the Authorization header',
  'Trong body': 'In the body',
  'Để trống thì mỗi lần đăng nhập có một giá trị ngẫu nhiên':
    'Leave empty for a random value on each sign-in',
  'Cách tính challenge': 'Code challenge method',
  'Địa chỉ làm mới': 'Refresh token URL',
  'Để trống thì dùng địa chỉ lấy token': 'Leave empty to use the access token URL',
  'Token gửi đi': 'Token to send',
  'Tự làm mới khi token sắp hết hạn': 'Refresh automatically before the token expires',
  'Tham số thêm khi mở trang đăng nhập': 'Extra auth request parameters',
  'Tham số thêm khi lấy token': 'Extra token request parameters',
  'Tham số thêm khi làm mới': 'Extra refresh request parameters',
  'Lấy từ request đăng nhập': 'From a login request',
  'App gửi request đăng nhập khi chưa có token, khi token hết hạn, hoặc gặp mã 401.':
    'The app sends the login request when there is no token, when it expires, or on a 401.',
  'Lấy token trong': 'Take the token from',
  'Body dạng JSON': 'JSON body',
  'Nằm ở': 'Located at',
  'Thời hạn': 'Lifetime',
  'Dùng tới khi server trả 401': 'Use until the server answers 401',
  'Theo số phút': 'A number of minutes',
  'Theo một ô trong response': 'From a field in the response',
  'Số phút': 'Minutes',
  'Ô ghi thời hạn': 'Expiry field',
  'Số giây còn lại, hoặc thời điểm hết hạn': 'Seconds left, or the expiry time',
  'Tên header': 'Header name',
};
