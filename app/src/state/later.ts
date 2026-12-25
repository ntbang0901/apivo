/** Một lần ghi được dồn lại, để gõ nhanh không thành hàng chục lần ghi. */
interface Write {
  timer: ReturnType<typeof setTimeout>;
  run: () => Promise<unknown>;
}

const waiting = new Map<string, Write>();
const running = new Set<Promise<unknown>>();

function start(key: string): void {
  const write = waiting.get(key);
  if (!write) return;
  waiting.delete(key);
  clearTimeout(write.timer);
  const work: Promise<unknown> = write
    .run()
    // Nơi gọi tự báo lỗi nếu lỗi đó đáng báo.
    .catch(() => {})
    .finally(() => running.delete(work));
  running.add(work);
}

/** Đợi `delay` mili giây rồi ghi. Gọi lại với cùng `key` trước lúc đó thì việc mới thay việc cũ. */
export function writeLater(key: string, delay: number, run: () => Promise<unknown>): void {
  clearTimeout(waiting.get(key)?.timer);
  waiting.set(key, { run, timer: setTimeout(() => start(key), delay) });
}

/** Còn đợi, chưa bắt đầu ghi. */
export const isWaiting = (key: string): boolean => waiting.has(key);

/** Ghi ngay mọi thứ còn chờ và đợi xong. Phải gọi trước khi đổi workspace và trước khi tắt app. */
export async function writeNow(): Promise<void> {
  while (waiting.size || running.size) {
    for (const key of [...waiting.keys()]) start(key);
    await Promise.all(running);
  }
}
