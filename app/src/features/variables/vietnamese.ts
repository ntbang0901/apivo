import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Requests also sent': 'Các request gửi kèm',
  'View and edit the variable at the cursor': 'Xem và sửa variable ở con trỏ',
  'Temporary value': 'Giá trị thử',
  'A temporary value stays in memory and is gone when the app closes.':
    'Giá trị thử nằm trong bộ nhớ, tắt app là mất.',
  'Changes this machine only. The shared file stays as it is.':
    'Chỉ đổi trên máy này, file chung giữ nguyên.',
  'Adding it stores the value on this machine only, not in a workspace file yet.':
    'Thêm vào thì giá trị chỉ lưu trên máy này, chưa vào file workspace.',
  'Try it': 'Dùng thử',
  'Add to': 'Thêm vào',
  'Asked on every send, hidden, and never remembered.':
    'App hỏi giá trị mỗi lần gửi, che đi và không nhớ lại.',
  'Asked when you send, and never written to a file.':
    'App hỏi giá trị lúc gửi, không ghi vào file nào.',
  'Reads {path} when you send.': 'Đọc file {path} lúc gửi.',
  'Takes {path} from the latest response of “{request}”.':
    'Lấy {path} trong response mới nhất của “{request}”.',
  'Takes the whole latest response of “{request}”.': 'Lấy cả response mới nhất của “{request}”.',
  'There is no function named {name}': 'Không có hàm tên {name}',
  'Then applies: {calls}': 'Rồi đưa qua: {calls}',
  'Hides the value in {scope}: {value}': 'Che giá trị ở {scope}: {value}',
  'Open where it is defined': 'Mở nơi khai báo',
  'Rename…': 'Đổi tên…',
  'Find uses': 'Tìm nơi dùng',
  'No value yet': 'Chưa có giá trị',
  'Create a variable from the selection': 'Tạo variable từ chữ đang chọn',
  'URL-encode': 'Mã hóa URL',
  'URL-decode': 'Giải mã URL',
  'Base64-encode': 'Mã hóa Base64',
  'Base64-decode': 'Giải mã Base64',
  'View JWT': 'Xem JWT',
  'Rename variable {name}': 'Đổi tên variable {name}',
  'Declared in {place}. Everything that uses this variable changes with it, scripts included.':
    'Khai báo ở {place}. Mọi nơi dùng variable này đổi theo, kể cả trong script.',
  'Rename in {count} {count:place|places}': 'Đổi tên ở {count} chỗ',
  'Rename variable': 'Đổi tên variable',
  'New name': 'Tên mới',
  '{places} already has a variable with this name, pick another one':
    '{places} đã có variable tên này, hãy chọn tên khác',
  'Nothing uses this variable yet.': 'Chưa có chỗ nào dùng variable này.',
  'Other places also declare {name}. Requests reading it from there will use the new name too, so rename it here as well:':
    'Nơi khác cũng có variable tên {name}. Request đang lấy giá trị ở đó cũng đổi theo tên mới, nên hãy đổi luôn những nơi này:',
  '{places} already declares {name}. The one with higher priority will hide the other.':
    '{places} đã có variable tên {name}, nơi được ưu tiên hơn sẽ che nơi còn lại.',
  'Scripts in {names} build variable names at run time. Check them yourself.':
    'Script của {names} gọi variable bằng tên chỉ biết lúc chạy, hãy tự xem lại.',
  "The files of {names} are broken, so they couldn't be searched.":
    'File của {names} đang hỏng nên không tìm được trong đó.',
  '{count} of them {count:is a value|are values} kept only on this machine.':
    'Trong đó có {count} giá trị riêng của máy này.',
  "Couldn't rename the variable": 'Chưa đổi được tên variable',
  'Renamed {name} to {to}': 'Đã đổi {name} thành {to}',
  '{count} {count:use|uses} changed with it.': '{count} chỗ dùng đã đổi theo.',
  '{count} {count:place still uses|places still use} {name}': 'Còn {count} chỗ dùng tên cũ {name}',
  'Update them…': 'Đổi theo…',
  'Uses of {name}': 'Nơi dùng {name}',
  '{count} {count:use|uses} of the variable declared in {place}.':
    '{count} chỗ dùng variable khai báo ở {place}.',
  'and {count} more {count:use|uses}': 'và {count} chỗ dùng khác',
  'Rename everywhere…': 'Đổi tên ở mọi nơi dùng…',
  'Base64-encode for URLs, without =': 'Mã hóa Base64 dạng dùng trong URL, không có dấu =',
  'Write as hex': 'Viết dạng hex',
  'MD5 hash': 'Băm MD5',
  'SHA-1 hash': 'Băm SHA-1',
  'SHA-256 hash': 'Băm SHA-256',
  'SHA-512 hash': 'Băm SHA-512',
  'Sign with HMAC-MD5 and a key': 'Ký HMAC-MD5 bằng một khóa',
  'Sign with HMAC-SHA1 and a key': 'Ký HMAC-SHA1 bằng một khóa',
  'Sign with HMAC-SHA256 and a key': 'Ký HMAC-SHA256 bằng một khóa',
  'Sign with HMAC-SHA512 and a key': 'Ký HMAC-SHA512 bằng một khóa',
  'Encode for use in a URL': 'Mã hóa để đặt vào URL',
  'Decode text taken from a URL': 'Giải mã chữ lấy từ URL',
  'Write as a JSON string, quotes included': 'Viết thành một chuỗi JSON, có cả dấu ngoặc kép',
  Uppercase: 'Đổi thành chữ hoa',
  Lowercase: 'Đổi thành chữ thường',
  'Trim spaces at both ends': 'Bỏ khoảng trắng ở hai đầu',
  'Format a date and time': 'Viết thời điểm theo mẫu',
  'OTP code': 'Mã OTP',
  'Ask for the value right before sending': 'Hỏi giá trị ngay trước khi gửi',
  "Take from another request's response": 'Lấy từ response của request khác',
  'Read a file': 'Đọc nội dung một file',
  Insert: 'Chèn',
  'Find a request': 'Tìm request',
  'No such request': 'Không có request này',
  'Choose a request': 'Chọn một request',
  'Send this request': 'Gửi request này',
  'Which part': 'Lấy phần nào',
  'Click a value above, or type a JSONPath. Leave empty for the whole body.':
    'Bấm vào một giá trị ở trên, hoặc gõ JSONPath. Để trống là lấy cả body.',
  'When there is no response yet': 'Khi chưa có response',
  'Report an error, never send it': 'Báo lỗi, không tự gửi',
  'Send that request': 'Tự gửi request đó',
  'Send it, and resend after 15 minutes': 'Tự gửi, và gửi lại khi đã quá 15 phút',
  'Send it, and resend after 1 hour': 'Tự gửi, và gửi lại khi đã quá 1 giờ',
  'Resend every time': 'Lần nào cũng gửi lại',
  'The path contains braces, so it cannot be written inside {{ }}.':
    'Đường dẫn có dấu ngoặc nhọn nên không viết được trong {{ }}.',
  'This request has no response yet.': 'Request này chưa có response nào.',
  'The body is too large to show here. Type the path instead.':
    'Body quá lớn để hiện ở đây. Hãy gõ đường dẫn.',
  'The body is not JSON. You can take the whole body or a header.':
    'Body không phải JSON. Lấy được cả body, hoặc một header.',
  'Collapse {path}': 'Gấp {path}',
  'Expand {path}': 'Mở {path}',
  'Choose {path}': 'Chọn {path}',
  'Copy a variable that reads this value': 'Chép variable lấy giá trị này',
  'Paste it into another request and the app takes this value from the latest response.':
    'Dán vào request khác, app sẽ lấy giá trị này từ response mới nhất.',
  'Fill in before sending': 'Điền trước khi gửi',
  'Fill in before running': 'Điền trước khi chạy',
  'Fill in for “{name}”': 'Điền cho “{name}”',
  'This request is sent too because another one needs its response.':
    'Request này được gửi kèm vì một request khác cần response của nó.',
  'Not remembered, and hidden in history.': 'Không nhớ lại, và bị che trong history.',
  'The script was left as it is': 'Script được giữ nguyên',
  'Select a whole string or number to have it replaced with the variable.':
    'Chọn trọn một chuỗi hoặc một số thì app mới thay được bằng variable.',
  'Could not paste': 'Không dán được',
  'Issued at': 'Cấp lúc',
  'Valid from': 'Dùng được từ',
  'JWT contents': 'Nội dung JWT',
  'The app only reads it. The signature is not checked.': 'App chỉ đọc nội dung, chưa kiểm chữ ký.',
  'Copy payload': 'Sao chép nội dung',
  Header: 'Header',
  'Also replace {count} other identical {count:place|places} in this request':
    'Thay cả {count} chỗ giống hệt khác trong request này',
  'Replaced {count} {count:place|places} with {{{name}}}': 'Đã thay {count} chỗ bằng {{{name}}}',
  'The request has been edited since, so this cannot be undone':
    'Request đã được sửa tiếp nên không hoàn tác được',
  'The name cannot contain braces or a pipe': 'Tên không được có dấu ngoặc nhọn hay dấu gạch đứng',
  'The name cannot start with $ or ?': 'Tên không được bắt đầu bằng $ hay ?',
};
