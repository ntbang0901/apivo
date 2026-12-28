import { vietnamese as parts } from '@/features/parts/changes/vietnamese';
import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  ...parts,
  'Change history': 'Change history',
  'Show the change history of the open item': 'Xem change history của phần tử đang mở',
  'Show workspace activity': 'Xem hoạt động của workspace',
  Activity: 'Hoạt động',
  'On this machine': 'Trên máy này',
  'Saving first puts the current version in the history too, so you can always come back to it.':
    'Lưu trước thì bản đang có cũng nằm trong history, muốn quay lại lúc nào cũng được.',
  'Could not restore': 'Chưa đưa về được',
  'Restored the old version': 'Đã đưa về bản cũ',
  'The version before that is still in the history.': 'Bản trước đó vẫn nằm trong history.',
  '{name}, {when}': '{name}, {when}',
  'Compare with': 'So với',
  'What this version changed': 'Bản này đổi gì',
  'How it differs from now': 'Khác gì với đang có',
  'Show secret values': 'Hiện giá trị bí mật',
  'Restore this version': 'Đưa về bản này',
  'The current content is exactly this version.': 'Đang có giống hệt bản này.',
  'Before this version': 'Trước bản này',
  'This version': 'Bản này',
  Current: 'Đang có',
  Open: 'Mở',
  'Restore only {part} from this version': 'Đưa riêng {part} về bản này',
  Restore: 'Khôi phục',
  'Move to trash': 'Vào thùng rác',
  'Restored {count} {count:item|items} to {when}': 'Đã đưa {count} mục về lúc {when}',
  'Restore “{name}” to {when}': 'Đưa “{name}” về lúc {when}',
  'Everything inside goes back to how it was then. Things created later move to the trash, and the current versions stay in the history.':
    'Mọi thứ bên trong trở về như lúc đó. Thứ tạo sau đó vào thùng rác, và bản đang có vẫn nằm trong history.',
  'It is already exactly as it was then.': 'Đang giống hệt lúc đó.',
  'What will change': 'Sẽ đổi những gì',
  'Restore everything to this point…': 'Đưa tất cả về lúc này…',
  'Show {count} older {count:entry|entries}': 'Xem thêm {count} lần cũ hơn',
  'Save the request to a collection to get a history':
    'Lưu request vào collection thì mới có history',
  'No changes have been recorded yet': 'Chưa có thay đổi nào được ghi lại',
  'From the next save on, older versions are kept here.':
    'Từ lần lưu sau, mỗi bản cũ được giữ lại ở đây.',
  'No activity yet': 'Chưa có hoạt động nào',
  'Anything you create, change, move, delete or import shows up here.':
    'Tạo, sửa, chuyển, xóa hay nhập gì thì hiện ở đây.',
};
