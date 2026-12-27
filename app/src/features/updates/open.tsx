import { openDialog } from '@/ui/dialogs';
import { checkForUpdate } from './state';
import { UpdateDialog } from './UpdateDialog';

let isOpen = false;

export function openUpdate(): void {
  if (isOpen) return;
  isOpen = true;
  void openDialog((close) => <UpdateDialog onClose={() => close()} />).finally(() => {
    isOpen = false;
  });
}

/** Người dùng tự bấm, nên kết quả nào cũng được nói ra trong hộp thoại, kể cả khi không có gì mới. */
export function askForUpdate(): void {
  openUpdate();
  void checkForUpdate();
}
