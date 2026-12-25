import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Server đã nhận header và đang chờ phần body.':
    'The server has the headers and is waiting for the body.',
  'Server đồng ý đổi sang giao thức khác, ví dụ WebSocket.':
    'The server agrees to switch protocols, for example to WebSocket.',
  'Server đã nhận request và vẫn đang xử lý.':
    'The server has the request and is still working on it.',
  'Server gửi trước vài header để tải sẵn, response thật sẽ tới sau.':
    'The server sent some headers early so resources can be preloaded. The real response follows.',
  'Request thành công.': 'The request succeeded.',
  'Đã tạo xong. Địa chỉ của thứ vừa tạo thường nằm ở header Location.':
    'Something was created. Its address is usually in the Location header.',
  'Server đã nhận việc nhưng chưa làm xong.':
    'The server accepted the work but has not finished it.',
  'Thành công, nhưng nội dung đã bị một proxy ở giữa sửa lại.':
    'Success, but a proxy in between changed the content.',
  'Thành công và không có gì để trả về.': 'Success, with nothing to return.',
  'Thành công. Server muốn bên gửi xóa trắng form vừa nhập.':
    'Success. The server wants the sender to clear the form.',
  'Chỉ là một phần nội dung, theo header Range đã gửi.':
    'Only part of the content, as asked by the Range header.',
  'Mỗi việc trong request có kết quả riêng, xem trong body.':
    'Each operation in the request has its own result. See the body.',
  'Những mục này đã được liệt kê ở phần trước của response.':
    'These items were already listed earlier in the response.',
  'Nội dung là phần thay đổi so với bản đã có.':
    'The content is the difference from a version you already have.',
  'Có nhiều bản để chọn, server không tự chọn giúp.':
    'There are several versions and the server did not pick one.',
  'Địa chỉ này đã chuyển hẳn sang chỗ khác.': 'This address has moved for good.',
  'Tạm thời lấy ở địa chỉ khác.': 'Temporarily available at another address.',
  'Kết quả nằm ở địa chỉ khác, lấy bằng GET.':
    'The result is at another address. Fetch it with GET.',
  'Nội dung chưa đổi so với bản đã có, nên server không gửi lại.':
    'The content has not changed since your copy, so the server did not resend it.',
  'Phải đi qua một proxy. Mã này không còn được dùng.':
    'A proxy is required. This code is no longer used.',
  'Tạm thời chuyển sang địa chỉ khác, giữ nguyên method và body.':
    'Temporarily moved. Keep the same method and body.',
  'Đã chuyển hẳn sang địa chỉ khác, giữ nguyên method và body.':
    'Moved for good. Keep the same method and body.',
  'Server không hiểu request này.': 'The server could not understand this request.',
  'Server chưa biết bạn là ai: thiếu thông tin đăng nhập, hoặc thông tin đó sai hay đã hết hạn.':
    'The server does not know who you are: credentials are missing, wrong or expired.',
  'Phải trả phí hoặc đã dùng hết hạn mức.': 'Payment is required, or a quota has run out.',
  'Server biết bạn là ai nhưng không cho làm việc này.':
    'The server knows who you are but does not allow this.',
  'Không có gì ở địa chỉ này.': 'There is nothing at this address.',
  'Địa chỉ này có thật nhưng không nhận method vừa dùng.':
    'The address exists but does not accept this method.',
  'Server không có dạng nội dung nào khớp với header Accept.':
    'The server has no content type that matches the Accept header.',
  'Proxy ở giữa đòi đăng nhập.': 'A proxy in between requires you to sign in.',
  'Server chờ mãi mà chưa nhận xong request.': 'The server gave up waiting for the whole request.',
  'Request đụng với trạng thái hiện tại, ví dụ trùng tên hoặc bản đang sửa đã cũ.':
    'The request conflicts with the current state, such as a duplicate name or an outdated version.',
  'Thứ này từng có nhưng đã bị xóa hẳn.': 'This used to exist and was removed for good.',
  'Server đòi phải có header Content-Length.': 'The server requires a Content-Length header.',
  'Điều kiện trong header như If-Match không còn đúng.':
    'A condition in a header such as If-Match is no longer true.',
  'Body lớn hơn mức server nhận.': 'The body is larger than the server accepts.',
  'URL dài hơn mức server nhận.': 'The URL is longer than the server accepts.',
  'Server không nhận loại nội dung này trong body.':
    'The server does not accept this content type in the body.',
  'Phần được hỏi trong header Range nằm ngoài nội dung.':
    'The requested Range is outside the content.',
  'Server không đáp ứng được header Expect.': 'The server could not meet the Expect header.',
  'Ấm trà không pha được cà phê. Mã này vốn là trò đùa, đôi khi dùng để chặn bot.':
    'A teapot cannot brew coffee. This code began as a joke and is sometimes used to block bots.',
  'Request tới nhầm server, thường vì dùng chung kết nối cho nhiều tên miền.':
    'The request reached the wrong server, usually because a connection was shared between domains.',
  'Đọc được body nhưng giá trị bên trong không hợp lệ.':
    'The body was readable but the values in it are not valid.',
  'Thứ này đang bị khóa.': 'The resource is locked.',
  'Việc này hỏng vì một việc khác nó dựa vào đã hỏng.':
    'This failed because something it depends on failed.',
  'Server không muốn xử lý request gửi quá sớm trong lúc bắt tay TLS.':
    'The server will not process a request sent this early in the TLS handshake.',
  'Server đòi dùng giao thức mới hơn, xem header Upgrade.':
    'The server requires a newer protocol. See the Upgrade header.',
  'Server đòi có điều kiện như If-Match, để không ghi đè nhầm.':
    'The server requires a condition such as If-Match to prevent accidental overwrites.',
  'Đã gửi quá nhiều request trong một khoảng thời gian.':
    'Too many requests were sent in a period of time.',
  'Header quá lớn, thường do cookie hoặc token quá dài.':
    'The headers are too large, often because of a long cookie or token.',
  'Bị chặn vì lý do pháp lý.': 'Blocked for legal reasons.',
  'Bên gửi ngắt kết nối trước khi server trả lời xong. Mã riêng của nginx.':
    'The sender closed the connection before the server finished. An nginx-specific code.',
  'Server gặp lỗi khi xử lý request này.': 'The server hit an error while handling this request.',
  'Server chưa làm chức năng này.': 'The server does not support this feature.',
  'Máy chủ trung gian nhận được câu trả lời hỏng từ server phía sau.':
    'A gateway got a bad answer from the server behind it.',
  'Server đang quá tải hoặc đang bảo trì.': 'The server is overloaded or under maintenance.',
  'Máy chủ trung gian chờ server phía sau quá lâu.':
    'A gateway waited too long for the server behind it.',
  'Server không nhận phiên bản HTTP này.': 'The server does not accept this HTTP version.',
  'Server cấu hình sai nên tự chọn nội dung vòng quanh.':
    'The server is misconfigured and loops while choosing content.',
  'Server hết chỗ chứa.': 'The server is out of storage.',
  'Server phát hiện mình đang xử lý vòng quanh.': 'The server found itself in an endless loop.',
  'Request thiếu phần mở rộng mà server cần.': 'The request lacks an extension the server needs.',
  'Mạng này đòi đăng nhập, thường là Wi-Fi công cộng.':
    'This network requires you to sign in, often public Wi-Fi.',
  'Cloudflare nhận được câu trả lời lạ từ server gốc.':
    'Cloudflare got an unexpected answer from the origin server.',
  'Server gốc từ chối kết nối từ Cloudflare.':
    'The origin server refused the connection from Cloudflare.',
  'Cloudflare nối tới server gốc quá lâu mà không được.':
    'Cloudflare timed out connecting to the origin server.',
  'Cloudflare không tìm được đường tới server gốc.':
    'Cloudflare could not reach the origin server.',
  'Cloudflare đã nối được nhưng server gốc trả lời quá chậm.':
    'Cloudflare connected, but the origin server answered too slowly.',
  'Cloudflare và server gốc không bắt tay TLS được.':
    'The TLS handshake between Cloudflare and the origin server failed.',
  'Chứng chỉ của server gốc không hợp lệ với Cloudflare.':
    'Cloudflare does not trust the origin server certificate.',
  'Thông tin tạm thời, response thật sẽ tới sau.':
    'Interim information. The real response follows.',
  'Phải làm thêm một bước, thường là sang địa chỉ khác.':
    'One more step is needed, usually another address.',
  'Server cho rằng request có chỗ sai.': 'The server found something wrong with the request.',
  'Server gặp lỗi, request có thể vẫn đúng.': 'The server failed. The request itself may be fine.',
  'Mã này không nằm trong chuẩn HTTP.': 'This code is not part of the HTTP standard.',
};
