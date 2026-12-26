import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'một giá trị viết thẳng': 'a value written in plain text',
  'giá trị đang cất trong biến bí mật hoặc két': 'a value kept in a secret variable or the vault',
  'một chuỗi trông như khóa': 'a string that looks like a key',
  'khóa riêng': 'a private key',
  'một JWT': 'a JWT',
  'mật khẩu trong chuỗi kết nối': 'a password in a connection string',
  'mật khẩu trong địa chỉ': 'a password in the address',
  'Header {name}': 'Header {name}',
  Header: 'Header',
  'Tham số {name}': 'Parameter {name}',
  'Tham số': 'Parameter',
  'Ô xác thực {name}': 'Auth field {name}',
  'Ô xác thực': 'Auth field',
  'Biến {name}': 'Variable {name}',
  'Ô {name} trong body': 'Body field {name}',
  'Bảng kiểm tra': 'Test table',
  'Ví dụ đã lưu': 'Saved example',
  'Tin nhắn': 'Message',
  'Một ô': 'A field',
  '{place} đang chứa {kind}': '{place} holds {kind}',
  'ở {count} chỗ': 'in {count} {count:place|places}',
  'Chưa ghi vào file cho tới khi xử lý xong.': 'Not written to the file until this is dealt with.',
  'File này vào Git, nên ai lấy repo cũng đọc được.':
    'This file goes into Git, so anyone with the repository can read it.',
  'Nó đang nằm nguyên văn trong file của workspace.': 'It sits as it is in the workspace files.',
  'Không phải bí mật, ghi lý do…': 'Not a secret, with a reason…',
  'Cách xử lý khác': 'Other ways to handle it',
  'Không phải bí mật': 'Not a secret',
  'Để sau': 'Later',
  'Tới ô': 'Go to field',
  'Còn {count} chỗ khác, hiện ra khi xử lý xong những chỗ trên.':
    '{count} more {count:place|places} will show once the ones above are handled.',
  '{count} mục đã được sửa tiếp nên để nguyên':
    '{count} {count:item was|items were} edited since, so left as they are',
  'Đã cất vào {name}, thay {count} chỗ': 'Kept in {name}, replaced {count} {count:place|places}',
  'Còn {count} chỗ chưa thay được, ví dụ trong “{name}”. Hãy sửa tay.':
    '{count} {count:place|places} could not be replaced, for example in “{name}”. Edit by hand.',
  'Chưa bỏ qua được': "Couldn't ignore it",
  'Đã ghi vào .s1post-scan. Giá trị này sẽ không bị nhắc nữa.':
    'Written to .s1post-scan. This value will not be reported again.',
  'Két chỉ nằm trên máy này. Mọi chỗ đang viết giá trị này sẽ được thay bằng {reference}.':
    'The vault stays on this machine. Every place holding this value will use {reference} instead.',
  'Tên trong két': 'Name in the vault',
  'Máy được nhận giá trị này': 'Hosts allowed to receive this value',
  'Cách nhau bằng dấu phẩy. Để trống là gửi tới máy nào cũng được.':
    'Separate with commas. Leave empty to allow any host.',
  'Lý do được ghi vào file .s1post-scan của workspace, cả nhóm cùng đọc được. File không chứa giá trị.':
    "The reason goes into the workspace's .s1post-scan file, readable by the whole team. The file holds no values.",
  'Bỏ qua giá trị này': 'Ignore this value',
  'Lý do (không bắt buộc)': 'Reason (optional)',
};
