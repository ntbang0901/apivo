import { platform } from '@/platform';
import { writeNow } from './later';

/** Quá lâu thì vẫn tắt: không đóng được app còn tệ hơn mất vài chữ cuối. */
const LIMIT = 3000;

const saveAll = () =>
  Promise.race([writeNow(), new Promise<void>((done) => setTimeout(done, LIMIT))]);

/** Những gì vừa gõ còn chờ ghi thì được ghi hết trước khi app tắt. */
export function saveBeforeLeaving(): void {
  platform.onClosing(saveAll);
  // Tắt từ Dock hay tắt máy không báo trước cho app, nên rời cửa sổ là ghi luôn.
  window.addEventListener('blur', () => void writeNow());
}
