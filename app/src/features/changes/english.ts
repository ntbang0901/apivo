import { english as parts } from '@/features/parts/changes/english';
import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  ...parts,
  'Lịch sử thay đổi': 'Change history',
  'Xem lịch sử thay đổi của phần tử đang mở': 'Show the change history of the open item',
  'Xem hoạt động của workspace': 'Show workspace activity',
  'Hoạt động': 'Activity',
  'Trên máy này': 'On this computer',
  'Lưu trước thì bản đang có cũng nằm trong lịch sử, muốn quay lại lúc nào cũng được.':
    'Saving first puts the current version in the history too, so you can always come back to it.',
  'Chưa đưa về được': 'Could not restore',
  'Đã đưa về bản cũ': 'Restored the old version',
  'Bản trước đó vẫn nằm trong lịch sử.': 'The version before that is still in the history.',
  '{name}, {when}': '{name}, {when}',
  'So với': 'Compare with',
  'Bản này đổi gì': 'What this version changed',
  'Khác gì với đang có': 'How it differs from now',
  'Hiện giá trị bí mật': 'Show secret values',
  'Lấy lại': 'Bring back',
  'Đưa về bản này': 'Restore this version',
  'Đang có giống hệt bản này.': 'The current content is exactly this version.',
  'Trước bản này': 'Before this version',
  'Bản này': 'This version',
  'Đang có': 'Current',
  'Mở§nút': 'Open',
  'Đưa riêng {part} về bản này': 'Restore only {part} from this version',
  'Đưa về': 'Restore',
  'Vào thùng rác': 'Move to trash',
  'Đã đưa {count} mục về lúc {when}': 'Restored {count} {count:item|items} to {when}',
  'Đưa “{name}” về lúc {when}': 'Restore “{name}” to {when}',
  'Mọi thứ bên trong trở về như lúc đó. Thứ tạo sau đó vào thùng rác, và bản đang có vẫn nằm trong lịch sử.':
    'Everything inside goes back to how it was then. Things created later move to the trash, and the current versions stay in the history.',
  'Đang giống hệt lúc đó.': 'It is already exactly as it was then.',
  'Sẽ đổi những gì': 'What will change',
  'Đưa tất cả về lúc này…': 'Restore everything to this point…',
  'Xem thêm {count} lần cũ hơn': 'Show {count} older {count:entry|entries}',
  'Lưu request vào collection thì mới có lịch sử':
    'Save the request to a collection to get a history',
  'Chưa có thay đổi nào được ghi lại': 'No changes have been recorded yet',
  'Từ lần lưu sau, mỗi bản cũ được giữ lại ở đây.':
    'From the next save on, older versions are kept here.',
  'Chưa có hoạt động nào': 'No activity yet',
  'Tạo, sửa, chuyển, xóa hay nhập gì thì hiện ở đây.':
    'Anything you create, change, move, delete or import shows up here.',
};
