import { openDialog } from '@/ui/dialogs';
import { checkForUpdate, isSeen } from './state';
import { UpdateDialog } from './UpdateDialog';

/** Mở hộp thoại cập nhật. Đang xem khung đó ở trang Giới thiệu thì thôi, không hiện hai lần. */
export function openUpdate(): void {
  if (isSeen()) return;
  void openDialog((close) => <UpdateDialog onClose={() => close()} />);
}

/** Người dùng tự bấm, nên kết quả nào cũng được nói ra, kể cả khi không có gì mới. */
export function askForUpdate(): void {
  openUpdate();
  void checkForUpdate();
}
