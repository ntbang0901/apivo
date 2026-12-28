import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Content types the sender can read.': 'Loại nội dung bên gửi đọc được.',
  'Device details the server wants the browser to send.':
    'Những thông tin về máy mà server muốn trình duyệt gửi kèm.',
  'Compression formats the sender can decode.': 'Kiểu nén bên gửi giải được.',
  'Languages the sender prefers.': 'Ngôn ngữ bên gửi muốn nhận.',
  'Content types the server accepts for PATCH.': 'Loại nội dung server nhận với method PATCH.',
  'Whether the server allows partial downloads.': 'Server có cho tải từng phần hay không.',
  'Lets pages from other origins send cookies.': 'Cho trang ở tên miền khác gửi kèm cookie.',
  'Headers that pages from other origins may send.':
    'Những header mà trang ở tên miền khác được gửi.',
  'Methods that pages from other origins may use.':
    'Những method mà trang ở tên miền khác được dùng.',
  'Which origins may read this response.': 'Trang ở tên miền nào được đọc response này.',
  'Headers that scripts from other origins can read.':
    'Những header mà script của trang khác đọc được.',
  'Seconds the browser remembers the CORS preflight result.':
    'Số giây trình duyệt nhớ kết quả hỏi trước của CORS.',
  'Asks in advance whether these headers are allowed.':
    'Hỏi trước xem có được gửi những header này không.',
  'Asks in advance whether this method is allowed.': 'Hỏi trước xem có được dùng method này không.',
  'Seconds this response has spent in a cache.': 'Số giây response này đã nằm trong bộ nhớ đệm.',
  'Methods this URL accepts.': 'Các method mà URL này nhận.',
  'Another way to reach the same service, such as HTTP/3.':
    'Cách khác để nối tới cùng dịch vụ, ví dụ HTTP/3.',
  'Credentials of the sender.': 'Thông tin đăng nhập của bên gửi.',
  'How long the content may be cached, and by whom.': 'Được giữ lại bao lâu, và ai được giữ.',
  'How a CDN may cache this response.': 'Cách CDN được giữ lại response này.',
  'Whether Cloudflare answered from its cache.': 'Cloudflare trả từ bộ nhớ đệm hay hỏi server gốc.',
  'Request ID at Cloudflare, useful when reporting problems.':
    'Mã của request ở Cloudflare, dùng khi báo lỗi.',
  'Tells the browser to clear data it kept for the site.':
    'Bảo trình duyệt xóa dữ liệu đã giữ của trang.',
  'Whether to keep the connection open afterwards.': 'Giữ hay đóng kết nối sau lượt này.',
  'Show in the page or download, with a file name.': 'Hiện trong trang hay tải về, kèm tên file.',
  'How the body is compressed in transit.': 'Body được nén kiểu gì trên đường truyền.',
  'Language of the content.': 'Ngôn ngữ của nội dung.',
  'Size of the body in transit, in bytes.': 'Số byte của body trên đường truyền.',
  'Direct URL of the returned content.': 'URL riêng của nội dung vừa trả về.',
  'Which part of the content this is.': 'Đoạn nào của nội dung đang được trả về.',
  'Where the page may load scripts, images and connections from.':
    'Trang được tải script, ảnh và kết nối từ đâu.',
  'Content type and character set of the body.': 'Loại nội dung và bảng mã của body.',
  'Cookies sent with the request.': 'Cookie gửi kèm request.',
  'The page may only embed resources that allow it.': 'Trang chỉ được nhúng những thứ đã cho phép.',
  'Whether the page shares its window group with other pages.':
    'Trang có dùng chung cửa sổ với trang khác không.',
  'Which sites may embed this content.': 'Trang nào được nhúng nội dung này.',
  'When the server created the response.': 'Lúc server tạo ra response.',
  'This API is, or will be, deprecated.': 'API này sắp bị bỏ hoặc đã bị bỏ.',
  'Version tag of the content. Send it back in If-None-Match to avoid downloading again.':
    'Dấu của phiên bản nội dung, gửi lại bằng If-None-Match để khỏi tải lại.',
  'What the sender wants confirmed before sending the body.':
    'Điều bên gửi muốn server xác nhận trước khi gửi body.',
  'After this time a cached copy is stale. Cache-Control wins over it.':
    'Sau lúc này thì bản giữ lại là cũ. Cache-Control được ưu tiên hơn.',
  'Original URL before passing through proxies.': 'URL ban đầu trước khi đi qua proxy.',
  'Domain and port being called.': 'Tên miền và cổng đang được gọi.',
  'Key that makes a retry safe from running twice.': 'Mã để gửi lại mà không bị làm hai lần.',
  'Proceed only if the version still matches this ETag.':
    'Chỉ làm khi phiên bản còn đúng như ETag này.',
  'Return content only if it changed after this time.': 'Chỉ trả nội dung nếu đã đổi sau lúc này.',
  'Return content only if the version differs from this ETag.':
    'Chỉ trả nội dung nếu phiên bản khác với ETag này.',
  'Continue a partial download only if the content is unchanged.':
    'Chỉ tải tiếp từng phần nếu nội dung chưa đổi.',
  'Proceed only if the content is unchanged since this time.':
    'Chỉ làm khi nội dung chưa đổi từ lúc này.',
  'How long the connection is kept and how often it can be reused.':
    'Kết nối được giữ bao lâu và dùng được mấy lần.',
  'When the content was last changed.': 'Lần cuối nội dung được sửa.',
  'Related URLs, such as the next page.': 'URL liên quan, ví dụ trang tiếp theo.',
  'URL to go to next, or of what was just created.': 'URL cần chuyển tới, hoặc của thứ vừa tạo.',
  'Which site caused this request.': 'Trang nào gây ra request này.',
  'Which browser features the page may use.':
    'Trang được dùng những tính năng nào của trình duyệt.',
  'Old way to avoid caches. Use Cache-Control now.':
    'Cách cũ để tránh bộ nhớ đệm, nay dùng Cache-Control.',
  'How the sender would like the server to respond.': 'Cách trả lời mà bên gửi mong muốn.',
  'How the proxy wants you to sign in.': 'Cách đăng nhập mà proxy đòi.',
  'Credentials for the proxy.': 'Thông tin đăng nhập vào proxy.',
  'Asks for only part of the content.': 'Chỉ xin một đoạn của nội dung.',
  'Requests allowed per time window.': 'Số request được gửi trong mỗi khoảng thời gian.',
  'Requests left in this window.': 'Số request còn được gửi trong khoảng này.',
  'When the limit resets.': 'Bao lâu nữa thì hạn mức được tính lại.',
  'The page this request came from.': 'Trang trước đó, nơi sinh ra request này.',
  'How much of the previous URL the browser may reveal.':
    'Trình duyệt được tiết lộ URL trang trước tới mức nào.',
  'How long to wait before trying again.': 'Chờ bao lâu rồi mới nên gửi lại.',
  'Software running on the server.': 'Phần mềm đang chạy ở server.',
  'How long each step took, measured by the server.': 'Server tự đo từng việc mất bao lâu.',
  'A cookie the server wants to set.': 'Cookie mà server muốn đặt.',
  'Only use HTTPS for this domain from now on.': 'Từ nay chỉ được nối tới tên miền này bằng HTTPS.',
  'When this API stops working.': 'Lúc API này ngừng chạy.',
  'Transfer encodings the sender accepts.': 'Cách truyền body mà bên gửi nhận được.',
  'ID for tracing the request across services.': 'Mã để lần theo request qua nhiều dịch vụ.',
  'Headers that arrive after the body.': 'Những header sẽ tới sau body.',
  'How the body is split in transit.': 'Cách body được chia ra khi truyền.',
  'Another protocol one side wants to switch to.': 'Giao thức khác mà một bên muốn chuyển sang.',
  'Software sending the request.': 'Phần mềm đang gửi request.',
  'Request headers this response depends on.':
    'Response thay đổi theo những header này của request.',
  'Proxies this message passed through.': 'Các proxy mà lượt này đã đi qua.',
  'How the server wants you to sign in.': 'Cách đăng nhập mà server đòi.',
  'Key for using the API.': 'Khóa để dùng API.',
  'Whether a cache in between had this content.':
    'Bộ nhớ đệm ở giữa có sẵn nội dung này hay không.',
  'Stops the browser from guessing the content type.': 'Cấm trình duyệt tự đoán loại nội dung.',
  'ID for finding this request in service logs.':
    'Mã để tìm request này trong log của các dịch vụ.',
  'Original address of the sender, recorded by a proxy.':
    'URL ban đầu của bên gửi, do proxy ghi lại.',
  'Original host, recorded by a proxy.': 'Tên miền ban đầu, do proxy ghi lại.',
  'Whether it began as HTTP or HTTPS, recorded by a proxy.':
    'Lúc đầu là HTTP hay HTTPS, do proxy ghi lại.',
  'Whether the page may be embedded in another page.':
    'Trang này có được nhúng vào trang khác không.',
  'Technology behind the server. Best turned off to reveal less.':
    'Công nghệ phía server. Nên tắt để khỏi lộ thông tin.',
  'ID of this request, useful in logs and problem reports.':
    'Mã của lần gửi này, dùng khi tìm trong log hoặc báo lỗi.',
  'An old browser filter that no longer has any effect.':
    'Bộ lọc cũ của trình duyệt, nay không còn tác dụng.',
  'The mock only returns examples whose request body is identical.':
    'Mock chỉ trả example có body request giống hệt.',
  'The mock also compares the headers listed here.':
    'Mock so cả những header có tên liệt kê ở đây.',
  'The mock picks an example with this status.': 'Mock chọn example có status này.',
  'The mock waits this many milliseconds before answering.':
    'Mock chờ chừng này mili giây rồi mới trả.',
  'The mock picks the example with this ID.': 'Mock chọn đúng example mang ID này.',
  'The mock picks the example with this name.': 'Mock chọn example mang tên này.',
  'The mock answers using this scenario.': 'Mock trả lời theo kịch bản này.',
};
