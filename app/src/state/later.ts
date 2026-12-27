/** Một lần ghi được dồn lại, để gõ nhanh không thành hàng chục lần ghi. */
interface Write {
  timer: ReturnType<typeof setTimeout>;
  run: () => Promise<unknown>;
}

interface Attempt {
  run: Write['run'];
  /** Xong cả khi hỏng. */
  work: Promise<void>;
  failed: boolean;
}

const waiting = new Map<string, Write>();
/** Đang ghi, hoặc ghi hỏng và còn một lần thử lại lúc rời đi. */
const started = new Map<string, Attempt>();

function begin(key: string, run: Write['run']): void {
  // Lần sau đợi lần trước xong, để bản cũ tới chậm không ghi đè lên bản mới.
  const before = started.get(key);
  const attempt: Attempt = { run, work: Promise.resolve(), failed: false };
  attempt.work = (before && !before.failed ? before.work.then(run) : run()).then(
    () => {
      if (started.get(key) === attempt) started.delete(key);
    },
    // Nơi gọi tự báo lỗi nếu lỗi đó đáng báo.
    () => {
      attempt.failed = true;
    },
  );
  started.set(key, attempt);
}

/** Bắt đầu ghi ngay nếu còn đợi. */
export function writeSoon(key: string): void {
  const write = waiting.get(key);
  if (!write) return;
  waiting.delete(key);
  clearTimeout(write.timer);
  begin(key, write.run);
}

/** Đợi `delay` mili giây rồi ghi. Gọi lại với cùng `key` trước lúc đó thì việc mới thay việc cũ. */
export function writeLater(key: string, delay: number, run: () => Promise<unknown>): void {
  clearTimeout(waiting.get(key)?.timer);
  waiting.set(key, { run, timer: setTimeout(() => writeSoon(key), delay) });
}

/** Còn đợi, chưa bắt đầu ghi. */
export const isWaiting = (key: string): boolean => waiting.has(key);

/**
 * Ghi ngay mọi thứ còn chờ, thử lại những lần đã hỏng, và đợi xong. Phải gọi trước khi đổi
 * workspace và trước khi tắt app.
 */
export async function writeNow(): Promise<void> {
  for (const [key, { failed, run }] of [...started]) {
    if (failed && !waiting.has(key)) begin(key, run);
  }
  for (;;) {
    for (const key of [...waiting.keys()]) writeSoon(key);
    const busy = [...started.values()].filter(({ failed }) => !failed);
    if (!busy.length) break;
    await Promise.all(busy.map(({ work }) => work));
  }
  // Giữ lại nữa thì lần thử sau có thể ghi nhầm vào workspace khác.
  for (const [key, { failed }] of [...started]) if (failed) started.delete(key);
}

/**
 * Trang sắp mất và không đợi được ai. Trình duyệt đã hủy những lời gọi đang dở, và từ chối cả lời
 * gọi mới từ lúc nó bắt đầu rời trang, nên mọi thứ chưa chắc đã ghi đều phải gửi lại.
 */
export function writeAgain(): void {
  const newest = new Map([...started, ...waiting].map(([key, { run }]) => [key, run]));
  for (const { timer } of waiting.values()) clearTimeout(timer);
  waiting.clear();
  for (const run of newest.values()) run().catch(() => {});
}
