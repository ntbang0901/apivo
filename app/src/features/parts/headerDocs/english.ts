import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Loại nội dung bên gửi đọc được.': 'Content types the sender can read.',
  'Những thông tin về máy mà server muốn trình duyệt gửi kèm.':
    'Device details the server wants the browser to send.',
  'Kiểu nén bên gửi giải được.': 'Compression formats the sender can decode.',
  'Ngôn ngữ bên gửi muốn nhận.': 'Languages the sender prefers.',
  'Loại nội dung server nhận với method PATCH.': 'Content types the server accepts for PATCH.',
  'Server có cho tải từng phần hay không.': 'Whether the server allows partial downloads.',
  'Cho trang ở tên miền khác gửi kèm cookie.': 'Lets pages from other origins send cookies.',
  'Những header mà trang ở tên miền khác được gửi.':
    'Headers that pages from other origins may send.',
  'Những method mà trang ở tên miền khác được dùng.':
    'Methods that pages from other origins may use.',
  'Trang ở tên miền nào được đọc response này.': 'Which origins may read this response.',
  'Những header mà script của trang khác đọc được.':
    'Headers that scripts from other origins can read.',
  'Số giây trình duyệt nhớ kết quả hỏi trước của CORS.':
    'Seconds the browser remembers the CORS preflight result.',
  'Hỏi trước xem có được gửi những header này không.':
    'Asks in advance whether these headers are allowed.',
  'Hỏi trước xem có được dùng method này không.': 'Asks in advance whether this method is allowed.',
  'Số giây response này đã nằm trong bộ nhớ đệm.': 'Seconds this response has spent in a cache.',
  'Các method mà địa chỉ này nhận.': 'Methods this address accepts.',
  'Cách khác để nối tới cùng dịch vụ, ví dụ HTTP/3.':
    'Another way to reach the same service, such as HTTP/3.',
  'Thông tin đăng nhập của bên gửi.': 'Credentials of the sender.',
  'Được giữ lại bao lâu, và ai được giữ.': 'How long the content may be cached, and by whom.',
  'Cách CDN được giữ lại response này.': 'How a CDN may cache this response.',
  'Cloudflare trả từ bộ nhớ đệm hay hỏi server gốc.': 'Whether Cloudflare answered from its cache.',
  'Mã của request ở Cloudflare, dùng khi báo lỗi.':
    'Request ID at Cloudflare, useful when reporting problems.',
  'Bảo trình duyệt xóa dữ liệu đã giữ của trang.':
    'Tells the browser to clear data it kept for the site.',
  'Giữ hay đóng kết nối sau lượt này.': 'Whether to keep the connection open afterwards.',
  'Hiện trong trang hay tải về, kèm tên file.': 'Show in the page or download, with a file name.',
  'Body được nén kiểu gì trên đường truyền.': 'How the body is compressed in transit.',
  'Ngôn ngữ của nội dung.': 'Language of the content.',
  'Số byte của body trên đường truyền.': 'Size of the body in transit, in bytes.',
  'Địa chỉ riêng của nội dung vừa trả về.': 'Direct address of the returned content.',
  'Đoạn nào của nội dung đang được trả về.': 'Which part of the content this is.',
  'Trang được tải script, ảnh và kết nối từ đâu.':
    'Where the page may load scripts, images and connections from.',
  'Loại nội dung và bảng mã của body.': 'Content type and character set of the body.',
  'Cookie gửi kèm request.': 'Cookies sent with the request.',
  'Trang chỉ được nhúng những thứ đã cho phép.': 'The page may only embed resources that allow it.',
  'Trang có dùng chung cửa sổ với trang khác không.':
    'Whether the page shares its window group with other pages.',
  'Trang nào được nhúng nội dung này.': 'Which sites may embed this content.',
  'Lúc server tạo ra response.': 'When the server created the response.',
  'API này sắp bị bỏ hoặc đã bị bỏ.': 'This API is, or will be, deprecated.',
  'Dấu của phiên bản nội dung, gửi lại bằng If-None-Match để khỏi tải lại.':
    'Version tag of the content. Send it back in If-None-Match to avoid downloading again.',
  'Điều bên gửi muốn server xác nhận trước khi gửi body.':
    'What the sender wants confirmed before sending the body.',
  'Sau lúc này thì bản giữ lại là cũ. Cache-Control được ưu tiên hơn.':
    'After this time a cached copy is stale. Cache-Control wins over it.',
  'Địa chỉ ban đầu trước khi đi qua proxy.': 'Original address before passing through proxies.',
  'Tên miền và cổng đang được gọi.': 'Domain and port being called.',
  'Mã để gửi lại mà không bị làm hai lần.': 'Key that makes a retry safe from running twice.',
  'Chỉ làm khi phiên bản còn đúng như ETag này.':
    'Proceed only if the version still matches this ETag.',
  'Chỉ trả nội dung nếu đã đổi sau lúc này.': 'Return content only if it changed after this time.',
  'Chỉ trả nội dung nếu phiên bản khác với ETag này.':
    'Return content only if the version differs from this ETag.',
  'Chỉ tải tiếp từng phần nếu nội dung chưa đổi.':
    'Continue a partial download only if the content is unchanged.',
  'Chỉ làm khi nội dung chưa đổi từ lúc này.':
    'Proceed only if the content is unchanged since this time.',
  'Kết nối được giữ bao lâu và dùng được mấy lần.':
    'How long the connection is kept and how often it can be reused.',
  'Lần cuối nội dung được sửa.': 'When the content was last changed.',
  'Địa chỉ liên quan, ví dụ trang tiếp theo.': 'Related addresses, such as the next page.',
  'Địa chỉ cần chuyển tới, hoặc của thứ vừa tạo.':
    'Address to go to next, or of what was just created.',
  'Trang nào gây ra request này.': 'Which site caused this request.',
  'Trang được dùng những tính năng nào của trình duyệt.':
    'Which browser features the page may use.',
  'Cách cũ để tránh bộ nhớ đệm, nay dùng Cache-Control.':
    'Old way to avoid caches. Use Cache-Control now.',
  'Cách trả lời mà bên gửi mong muốn.': 'How the sender would like the server to respond.',
  'Cách đăng nhập mà proxy đòi.': 'How the proxy wants you to sign in.',
  'Thông tin đăng nhập vào proxy.': 'Credentials for the proxy.',
  'Chỉ xin một đoạn của nội dung.': 'Asks for only part of the content.',
  'Số request được gửi trong mỗi khoảng thời gian.': 'Requests allowed per time window.',
  'Số request còn được gửi trong khoảng này.': 'Requests left in this window.',
  'Bao lâu nữa thì hạn mức được tính lại.': 'When the limit resets.',
  'Trang trước đó, nơi sinh ra request này.': 'The page this request came from.',
  'Trình duyệt được tiết lộ địa chỉ trang trước tới mức nào.':
    'How much of the previous address the browser may reveal.',
  'Chờ bao lâu rồi mới nên gửi lại.': 'How long to wait before trying again.',
  'Phần mềm đang chạy ở server.': 'Software running on the server.',
  'Server tự đo từng việc mất bao lâu.': 'How long each step took, measured by the server.',
  'Cookie mà server muốn đặt.': 'A cookie the server wants to set.',
  'Từ nay chỉ được nối tới tên miền này bằng HTTPS.': 'Only use HTTPS for this domain from now on.',
  'Lúc API này ngừng chạy.': 'When this API stops working.',
  'Cách truyền body mà bên gửi nhận được.': 'Transfer encodings the sender accepts.',
  'Mã để lần theo request qua nhiều dịch vụ.': 'ID for tracing the request across services.',
  'Những header sẽ tới sau body.': 'Headers that arrive after the body.',
  'Cách body được chia ra khi truyền.': 'How the body is split in transit.',
  'Giao thức khác mà một bên muốn chuyển sang.': 'Another protocol one side wants to switch to.',
  'Phần mềm đang gửi request.': 'Software sending the request.',
  'Response thay đổi theo những header này của request.':
    'Request headers this response depends on.',
  'Các proxy mà lượt này đã đi qua.': 'Proxies this message passed through.',
  'Cách đăng nhập mà server đòi.': 'How the server wants you to sign in.',
  'Khóa để dùng API.': 'Key for using the API.',
  'Bộ nhớ đệm ở giữa có sẵn nội dung này hay không.':
    'Whether a cache in between had this content.',
  'Cấm trình duyệt tự đoán loại nội dung.': 'Stops the browser from guessing the content type.',
  'Mã để tìm request này trong log của các dịch vụ.':
    'ID for finding this request in service logs.',
  'Địa chỉ ban đầu của bên gửi, do proxy ghi lại.':
    'Original address of the sender, recorded by a proxy.',
  'Tên miền ban đầu, do proxy ghi lại.': 'Original host, recorded by a proxy.',
  'Lúc đầu là HTTP hay HTTPS, do proxy ghi lại.':
    'Whether it began as HTTP or HTTPS, recorded by a proxy.',
  'Trang này có được nhúng vào trang khác không.':
    'Whether the page may be embedded in another page.',
  'Công nghệ phía server. Nên tắt để khỏi lộ thông tin.':
    'Technology behind the server. Best turned off to reveal less.',
  'Mã của lần gửi này, dùng khi tìm trong log hoặc báo lỗi.':
    'ID of this request, useful in logs and problem reports.',
  'Bộ lọc cũ của trình duyệt, nay không còn tác dụng.':
    'An old browser filter that no longer has any effect.',
  'Mock chỉ trả ví dụ có body request giống hệt.':
    'The mock only returns examples whose request body is identical.',
  'Mock so cả những header có tên liệt kê ở đây.':
    'The mock also compares the headers listed here.',
  'Mock chọn ví dụ có status này.': 'The mock picks an example with this status.',
  'Mock chờ chừng này mili giây rồi mới trả.':
    'The mock waits this many milliseconds before answering.',
  'Mock chọn đúng ví dụ mang ID này.': 'The mock picks the example with this ID.',
  'Mock chọn ví dụ mang tên này.': 'The mock picks the example with this name.',
  'Mock trả lời theo kịch bản này.': 'The mock answers using this scenario.',
};
