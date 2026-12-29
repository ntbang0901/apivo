import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Send in': 'Gửi trong',
  'Send in, row {row}': 'Gửi trong, dòng {row}',
  'Sign in with the browser. Recommended.': 'Đăng nhập trên trình duyệt. Nên dùng khi có thể.',
  'Sign in with the browser, for apps with a client secret.':
    'Đăng nhập trên trình duyệt, cho ứng dụng có client secret.',
  "The app's own token, nobody signs in.": 'Token của chính ứng dụng, không cần ai đăng nhập.',
  'Sends the username and password directly.': 'Gửi thẳng tên đăng nhập và mật khẩu.',
  'Enter a short code on a phone or another machine.':
    'Nhập một mã ngắn trên điện thoại hoặc máy khác.',
  'Legacy, only when the server offers nothing else.':
    'Kiểu cũ, chỉ dùng khi server không có kiểu nào khác.',
  'Paste an existing token': 'Dán token có sẵn',
  "The app won't get or refresh tokens.": 'App không tự lấy hay làm mới token.',
  "Don't get another token when the server answers 401": 'Không lấy token khác khi server trả 401',
  'Gets an access token from an authorization server and sends it with the request.':
    'Lấy access token từ server đăng nhập rồi gửi kèm request.',
  'Grant type': 'Grant type',
  'Auth URL': 'Auth URL',
  'Device authorization URL': 'Device authorization URL',
  'Access token URL': 'URL lấy token',
  "Register exactly this URL in your provider's console. Leave empty to let the app choose a port.":
    'Khai đúng URL này trong console của nhà cung cấp. Để trống thì app tự chọn cổng.',
  'Token name': 'Tên token',
  'Client authentication': 'Client authentication',
  'In the Authorization header': 'Trong header Authorization',
  'In the body': 'Trong body',
  'Leave empty for a random value on each sign-in':
    'Để trống thì mỗi lần đăng nhập có một giá trị ngẫu nhiên',
  'Code challenge method': 'Cách tính challenge',
  'Refresh token URL': 'Refresh token URL',
  'Leave empty to use the access token URL': 'Để trống thì dùng URL lấy token',
  'Token to send': 'Token gửi đi',
  'Refresh automatically before the token expires': 'Tự làm mới khi token sắp hết hạn',
  'Extra auth request parameters': 'Param thêm cho auth request',
  'Extra token request parameters': 'Param thêm cho token request',
  'Extra refresh request parameters': 'Param thêm cho refresh request',
  'From a login request': 'Lấy từ request đăng nhập',
  'The app sends the login request when there is no token, when it expires, or on a 401.':
    'App gửi request đăng nhập khi chưa có token, khi token hết hạn, hoặc gặp mã 401.',
  'Take the token from': 'Lấy token trong',
  'JSON body': 'Body dạng JSON',
  'Located at': 'Nằm ở',
  Lifetime: 'Thời hạn',
  'Use until the server answers 401': 'Dùng tới khi server trả 401',
  'A number of minutes': 'Theo số phút',
  'From a field in the response': 'Theo một ô trong response',
  Minutes: 'Số phút',
  'Expiry field': 'Ô ghi thời hạn',
  'Seconds left, or the expiry time': 'Số giây còn lại, hoặc thời điểm hết hạn',
  'Header name': 'Tên header',
};
