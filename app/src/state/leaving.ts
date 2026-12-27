import { platform } from '@/platform';
import { writeAgain, writeNow } from './later';
import { stopReceiving } from './send';

/** Quá lâu thì vẫn tắt: không đóng được app còn tệ hơn mất vài chữ cuối. */
const LIMIT = 3000;

const saveAll = () =>
  Promise.race([
    Promise.all([writeNow(), stopReceiving()]).then(() => {}),
    new Promise<void>((done) => setTimeout(done, LIMIT)),
  ]);

function hurry(): void {
  writeAgain();
  void stopReceiving();
}

/** Vẽ lại từ đầu mà không mất gì: tab, bố cục và chữ chưa lưu đều được ghi trước. */
export async function reloadWindow(): Promise<void> {
  await saveAll();
  platform.reload();
}

/** Những gì vừa gõ còn chờ ghi thì được ghi hết trước khi app tắt. */
export function saveBeforeLeaving(): void {
  platform.onClosing(saveAll);
  // Tải lại trang hay đóng tab trình duyệt thì không ai đợi app ghi xong.
  window.addEventListener('pagehide', hurry);
  // Tắt từ Dock hay tắt máy không báo trước cho app, nên rời cửa sổ là ghi luôn.
  window.addEventListener('blur', () => void writeNow());
}
