import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Các request gửi kèm': 'Requests sent along',
  'Xem và sửa biến ở con trỏ': 'View and edit the variable at the cursor',
  'Giá trị thử': 'Trial value',
  'Giá trị thử nằm trong bộ nhớ, tắt app là mất.':
    'A trial value stays in memory and is gone when the app closes.',
  'Chỉ đổi trên máy này, file chung giữ nguyên.':
    'Changes this machine only. The shared file stays as it is.',
  'Thêm vào thì giá trị chỉ lưu trên máy này, chưa vào file workspace.':
    'Adding it stores the value on this machine only, not in a workspace file yet.',
  'Dùng thử': 'Try it',
  'Thêm vào': 'Add to',
  'App hỏi giá trị mỗi lần gửi, che đi và không nhớ lại.':
    'Asked on every send, hidden, and never remembered.',
  'App hỏi giá trị lúc gửi, không ghi vào file nào.':
    'Asked when you send, and never written to a file.',
  'Đọc file {path} lúc gửi.': 'Reads {path} when you send.',
  'Lấy {path} trong response mới nhất của “{request}”.':
    'Takes {path} from the latest response of “{request}”.',
  'Lấy cả response mới nhất của “{request}”.': 'Takes the whole latest response of “{request}”.',
  'Không có hàm tên {name}': 'There is no function named {name}',
  'Rồi đưa qua: {calls}': 'Then applies: {calls}',
  'Che giá trị ở {scope}: {value}': 'Hides the value in {scope}: {value}',
  'Mở nơi khai báo': 'Open where it is defined',
  'Đổi tên…': 'Rename…',
  'Tìm nơi dùng': 'Find uses',
  'Chưa có giá trị': 'No value yet',
  'Tạo biến từ chữ đang chọn': 'Create a variable from the selection',
  'Mã hóa URL': 'URL-encode',
  'Giải mã URL': 'URL-decode',
  'Mã hóa Base64': 'Base64-encode',
  'Giải mã Base64': 'Base64-decode',
  'Xem JWT': 'View JWT',
  'Đổi tên biến {name}': 'Rename variable {name}',
  'Khai báo ở {place}. Mọi nơi dùng biến này đổi theo, kể cả trong script.':
    'Declared in {place}. Everything that uses this variable changes with it, scripts included.',
  'Đổi tên ở {count} chỗ': 'Rename in {count} {count:place|places}',
  'Đổi tên biến': 'Rename variable',
  'Tên mới': 'New name',
  '{places} đã có biến tên này, hãy chọn tên khác':
    '{places} already has a variable with this name, pick another one',
  'Chưa có chỗ nào dùng biến này.': 'Nothing uses this variable yet.',
  'Nơi khác cũng có biến tên {name}. Request đang lấy giá trị ở đó cũng đổi theo tên mới, nên hãy đổi luôn những nơi này:':
    'Other places also declare {name}. Requests reading it from there will use the new name too, so rename it here as well:',
  '{places} đã có biến tên {name}, nơi được ưu tiên hơn sẽ che nơi còn lại.':
    '{places} already declares {name}. The one with higher priority will hide the other.',
  'Script của {names} gọi biến bằng tên chỉ biết lúc chạy, hãy tự xem lại.':
    'Scripts in {names} build variable names at run time. Check them yourself.',
  'File của {names} đang hỏng nên không tìm được trong đó.':
    "The files of {names} are broken, so they couldn't be searched.",
  'Trong đó có {count} giá trị riêng của máy này.':
    '{count} of them {count:is a value|are values} kept only on this machine.',
  'Chưa đổi được tên biến': "Couldn't rename the variable",
  'Đã đổi {name} thành {to}': 'Renamed {name} to {to}',
  '{count} chỗ dùng đã đổi theo.': '{count} {count:use|uses} changed with it.',
  'Còn {count} chỗ dùng tên cũ {name}': '{count} {count:place still uses|places still use} {name}',
  'Đổi theo…': 'Update them…',
  'Nơi dùng {name}': 'Uses of {name}',
  '{count} chỗ dùng biến khai báo ở {place}.':
    '{count} {count:use|uses} of the variable declared in {place}.',
  'và {count} chỗ dùng khác': 'and {count} more {count:use|uses}',
  'Đổi tên ở mọi nơi dùng…': 'Rename everywhere…',
  'Mã hóa Base64 dạng dùng trong URL, không có dấu =': 'Base64-encode for URLs, without =',
  'Viết dạng hex': 'Write as hex',
  'Băm MD5': 'MD5 hash',
  'Băm SHA-1': 'SHA-1 hash',
  'Băm SHA-256': 'SHA-256 hash',
  'Băm SHA-512': 'SHA-512 hash',
  'Ký HMAC-MD5 bằng một khóa': 'Sign with HMAC-MD5 and a key',
  'Ký HMAC-SHA1 bằng một khóa': 'Sign with HMAC-SHA1 and a key',
  'Ký HMAC-SHA256 bằng một khóa': 'Sign with HMAC-SHA256 and a key',
  'Ký HMAC-SHA512 bằng một khóa': 'Sign with HMAC-SHA512 and a key',
  'Mã hóa để đặt vào URL': 'Encode for use in a URL',
  'Giải mã chữ lấy từ URL': 'Decode text taken from a URL',
  'Viết thành một chuỗi JSON, có cả dấu ngoặc kép': 'Write as a JSON string, quotes included',
  'Đổi thành chữ hoa': 'Uppercase',
  'Đổi thành chữ thường': 'Lowercase',
  'Bỏ khoảng trắng ở hai đầu': 'Trim spaces at both ends',
  'Viết thời điểm theo mẫu': 'Format a date and time',
  'Mã OTP': 'OTP code',
  'Hỏi giá trị ngay trước khi gửi': 'Ask for the value right before sending',
  'Lấy từ response của request khác': "Take from another request's response",
  'Đọc nội dung một file': 'Read a file',
  Chèn: 'Insert',
  'Tìm request': 'Find a request',
  'Không có request này': 'No such request',
  'Chọn một request': 'Choose a request',
  'Gửi request này': 'Send this request',
  'Lấy phần nào': 'Which part',
  'Bấm vào một giá trị ở trên, hoặc gõ JSONPath. Để trống là lấy cả body.':
    'Click a value above, or type a JSONPath. Leave empty for the whole body.',
  'Khi chưa có response': 'When there is no response yet',
  'Báo lỗi, không tự gửi': 'Report an error, never send it',
  'Tự gửi request đó': 'Send that request',
  'Tự gửi, và gửi lại khi đã quá 15 phút': 'Send it, and resend after 15 minutes',
  'Tự gửi, và gửi lại khi đã quá 1 giờ': 'Send it, and resend after 1 hour',
  'Lần nào cũng gửi lại': 'Resend every time',
  'Đường dẫn có dấu ngoặc nhọn nên không viết được trong {{ }}.':
    'The path contains braces, so it cannot be written inside {{ }}.',
  'Request này chưa có response nào.': 'This request has no response yet.',
  'Body quá lớn để hiện ở đây. Hãy gõ đường dẫn.':
    'The body is too large to show here. Type the path instead.',
  'Body không phải JSON. Lấy được cả body, hoặc một header.':
    'The body is not JSON. You can take the whole body or a header.',
  'Gấp {path}': 'Collapse {path}',
  'Mở {path}': 'Expand {path}',
  'Chọn {path}': 'Choose {path}',
  'Chép biến lấy giá trị này': 'Copy a variable that reads this value',
  'Dán vào request khác, app sẽ lấy giá trị này từ response mới nhất.':
    'Paste it into another request and the app takes this value from the latest response.',
  'Điền trước khi gửi': 'Fill in before sending',
  'Điền trước khi chạy': 'Fill in before running',
  'Điền cho “{name}”': 'Fill in for “{name}”',
  'Request này được gửi kèm vì một request khác cần response của nó.':
    'This request is sent too because another one needs its response.',
  'Không nhớ lại, và bị che trong lịch sử.': 'Not remembered, and hidden in history.',
  'Script được giữ nguyên': 'The script was left as it is',
  'Chọn trọn một chuỗi hoặc một số thì app mới thay được bằng biến.':
    'Select a whole string or number to have it replaced with the variable.',
  'Không dán được': 'Could not paste',
  'Cấp lúc': 'Issued at',
  'Dùng được từ': 'Valid from',
  'Nội dung JWT': 'JWT contents',
  'App chỉ đọc nội dung, chưa kiểm chữ ký.': 'The app only reads it. The signature is not checked.',
  'Sao chép nội dung': 'Copy payload',
  'Phần đầu': 'Header',
  'Thay cả {count} chỗ giống hệt khác trong request này':
    'Also replace {count} other identical {count:place|places} in this request',
  'Đã thay {count} chỗ bằng {{{name}}}': 'Replaced {count} {count:place|places} with {{{name}}}',
  'Request đã được sửa tiếp nên không hoàn tác được':
    'The request has been edited since, so this cannot be undone',
  'Tên không được có dấu ngoặc nhọn hay dấu gạch đứng': 'The name cannot contain braces or a pipe',
  'Tên không được bắt đầu bằng $ hay ?': 'The name cannot start with $ or ?',
};
