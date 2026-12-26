import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Xem và sửa biến ở con trỏ': 'View and edit the variable at the cursor',
  'Giá trị thử': 'Trial value',
  'Giá trị thử nằm trong bộ nhớ, tắt app là mất.':
    'A trial value stays in memory and is gone when the app closes.',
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
  'Tạo biến từ chỗ này…': 'Create a variable from this…',
  'Mã hóa URL': 'URL-encode',
  'Giải mã URL': 'URL-decode',
  'Mã hóa Base64': 'Base64-encode',
  'Giải mã Base64': 'Base64-decode',
  'Xem JWT': 'View JWT',
  'Điền trước khi gửi': 'Fill in before sending',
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
