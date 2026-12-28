import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'The server has the headers and is waiting for the body.':
    'Server đã nhận header và đang chờ phần body.',
  'The server agrees to switch protocols, for example to WebSocket.':
    'Server đồng ý đổi sang giao thức khác, ví dụ WebSocket.',
  'The server has the request and is still working on it.':
    'Server đã nhận request và vẫn đang xử lý.',
  'The server sent some headers early so resources can be preloaded. The real response follows.':
    'Server gửi trước vài header để tải sẵn, response thật sẽ tới sau.',
  'The request succeeded.': 'Request thành công.',
  'Something was created. Its URL is usually in the Location header.':
    'Đã tạo xong. URL của thứ vừa tạo thường nằm ở header Location.',
  'The server accepted the work but has not finished it.':
    'Server đã nhận việc nhưng chưa làm xong.',
  'Success, but a proxy in between changed the content.':
    'Thành công, nhưng nội dung đã bị một proxy ở giữa sửa lại.',
  'Success, with nothing to return.': 'Thành công và không có gì để trả về.',
  'Success. The server wants the sender to clear the form.':
    'Thành công. Server muốn bên gửi xóa trắng form vừa nhập.',
  'Only part of the content, as asked by the Range header.':
    'Chỉ là một phần nội dung, theo header Range đã gửi.',
  'Each operation in the request has its own result. See the body.':
    'Mỗi việc trong request có kết quả riêng, xem trong body.',
  'These items were already listed earlier in the response.':
    'Những mục này đã được liệt kê ở phần trước của response.',
  'The content is the difference from a version you already have.':
    'Nội dung là phần thay đổi so với bản đã có.',
  'There are several versions and the server did not pick one.':
    'Có nhiều bản để chọn, server không tự chọn giúp.',
  'This URL has moved permanently.': 'URL này đã chuyển hẳn sang chỗ khác.',
  'Temporarily available at another URL.': 'Tạm thời lấy ở URL khác.',
  'The result is at another URL. Fetch it with GET.': 'Kết quả nằm ở URL khác, lấy bằng GET.',
  'The content has not changed since your copy, so the server did not resend it.':
    'Nội dung chưa đổi so với bản đã có, nên server không gửi lại.',
  'A proxy is required. This code is no longer used.':
    'Phải đi qua một proxy. Mã này không còn được dùng.',
  'Temporarily moved. Keep the same method and body.':
    'Tạm thời chuyển sang URL khác, giữ nguyên method và body.',
  'Moved permanently. Keep the same method and body.':
    'Đã chuyển hẳn sang URL khác, giữ nguyên method và body.',
  'The server could not understand this request.': 'Server không hiểu request này.',
  'The server does not know who you are: credentials are missing, wrong or expired.':
    'Server chưa biết bạn là ai: thiếu thông tin đăng nhập, hoặc thông tin đó sai hay đã hết hạn.',
  'Payment is required, or a quota has run out.': 'Phải trả phí hoặc đã dùng hết hạn mức.',
  'The server knows who you are but does not allow this.':
    'Server biết bạn là ai nhưng không cho làm việc này.',
  'There is nothing at this URL.': 'Không có gì ở URL này.',
  'The URL exists but does not accept this method.':
    'URL này có thật nhưng không nhận method vừa dùng.',
  'The server has no content type that matches the Accept header.':
    'Server không có dạng nội dung nào khớp với header Accept.',
  'A proxy in between requires you to sign in.': 'Proxy ở giữa đòi đăng nhập.',
  'The server gave up waiting for the whole request.': 'Server chờ mãi mà chưa nhận xong request.',
  'The request conflicts with the current state, such as a duplicate name or an outdated version.':
    'Request đụng với trạng thái hiện tại, ví dụ trùng tên hoặc bản đang sửa đã cũ.',
  'This used to exist and was removed permanently.': 'Thứ này từng có nhưng đã bị xóa hẳn.',
  'The server requires a Content-Length header.': 'Server đòi phải có header Content-Length.',
  'A condition in a header such as If-Match is no longer true.':
    'Điều kiện trong header như If-Match không còn đúng.',
  'The body is larger than the server accepts.': 'Body lớn hơn mức server nhận.',
  'The URL is longer than the server accepts.': 'URL dài hơn mức server nhận.',
  'The server does not accept this content type in the body.':
    'Server không nhận loại nội dung này trong body.',
  'The requested Range is outside the content.':
    'Phần được hỏi trong header Range nằm ngoài nội dung.',
  'The server could not meet the Expect header.': 'Server không đáp ứng được header Expect.',
  'A teapot cannot brew coffee. This code began as a joke and is sometimes used to block bots.':
    'Ấm trà không pha được cà phê. Mã này vốn là trò đùa, đôi khi dùng để chặn bot.',
  'The request reached the wrong server, usually because a connection was shared between domains.':
    'Request tới nhầm server, thường vì dùng chung kết nối cho nhiều tên miền.',
  'The body was readable but the values in it are not valid.':
    'Đọc được body nhưng giá trị bên trong không hợp lệ.',
  'The resource is locked.': 'Thứ này đang bị khóa.',
  'This failed because something it depends on failed.':
    'Việc này hỏng vì một việc khác nó dựa vào đã hỏng.',
  'The server will not process a request sent this early in the TLS handshake.':
    'Server không muốn xử lý request gửi quá sớm trong lúc bắt tay TLS.',
  'The server requires a newer protocol. See the Upgrade header.':
    'Server đòi dùng giao thức mới hơn, xem header Upgrade.',
  'The server requires a condition such as If-Match to prevent accidental overwrites.':
    'Server đòi có điều kiện như If-Match, để không ghi đè nhầm.',
  'Too many requests were sent in a period of time.':
    'Đã gửi quá nhiều request trong một khoảng thời gian.',
  'The headers are too large, often because of a long cookie or token.':
    'Header quá lớn, thường do cookie hoặc token quá dài.',
  'Blocked for legal reasons.': 'Bị chặn vì lý do pháp lý.',
  'The sender closed the connection before the server finished. An nginx-specific code.':
    'Bên gửi ngắt kết nối trước khi server trả lời xong. Mã riêng của nginx.',
  'The server hit an error while handling this request.': 'Server gặp lỗi khi xử lý request này.',
  'The server does not support this feature.': 'Server chưa làm chức năng này.',
  'A gateway got a bad answer from the server behind it.':
    'Server trung gian nhận được câu trả lời hỏng từ server phía sau.',
  'The server is overloaded or under maintenance.': 'Server đang quá tải hoặc đang bảo trì.',
  'A gateway waited too long for the server behind it.':
    'Server trung gian chờ server phía sau quá lâu.',
  'The server does not accept this HTTP version.': 'Server không nhận phiên bản HTTP này.',
  'The server is misconfigured and loops while choosing content.':
    'Server cấu hình sai nên tự chọn nội dung vòng quanh.',
  'The server is out of storage.': 'Server hết chỗ chứa.',
  'The server found itself in an endless loop.': 'Server phát hiện mình đang xử lý vòng quanh.',
  'The request lacks an extension the server needs.': 'Request thiếu phần mở rộng mà server cần.',
  'This network requires you to sign in, often public Wi-Fi.':
    'Mạng này đòi đăng nhập, thường là Wi-Fi công cộng.',
  'Cloudflare got an unexpected answer from the origin server.':
    'Cloudflare nhận được câu trả lời lạ từ server gốc.',
  'The origin server refused the connection from Cloudflare.':
    'Server gốc từ chối kết nối từ Cloudflare.',
  'Cloudflare timed out connecting to the origin server.':
    'Cloudflare nối tới server gốc quá lâu mà không được.',
  'Cloudflare could not reach the origin server.':
    'Cloudflare không tìm được đường tới server gốc.',
  'Cloudflare connected, but the origin server answered too slowly.':
    'Cloudflare đã nối được nhưng server gốc trả lời quá chậm.',
  'The TLS handshake between Cloudflare and the origin server failed.':
    'Cloudflare và server gốc không bắt tay TLS được.',
  'Cloudflare does not trust the origin server certificate.':
    'Certificate của server gốc không hợp lệ với Cloudflare.',
  'Interim information. The real response follows.':
    'Thông tin tạm thời, response thật sẽ tới sau.',
  'One more step is needed, usually at another URL.':
    'Phải làm thêm một bước, thường là sang URL khác.',
  'The server found something wrong with the request.': 'Server cho rằng request có chỗ sai.',
  'The server failed. The request itself may be fine.': 'Server gặp lỗi, request có thể vẫn đúng.',
  'This code is not part of the HTTP standard.': 'Mã này không nằm trong chuẩn HTTP.',
};
