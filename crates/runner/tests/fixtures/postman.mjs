// Chạy các ca bằng postman-runtime, mỗi ca một tiến trình: ca làm Postman sập không kéo theo ca khác, và ca trước không
// để lại gì cho ca sau.
import { fork } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const AT_ONCE = 6;
const LIMIT = 90_000;
/** Ngôn ngữ cố định, để toLocaleString() không theo máy của người sinh lại. */
const ENV = { ...process.env, LC_ALL: 'en_US.UTF-8' };
const RECORDER = fileURLToPath(new URL('./recorder.mjs', import.meta.url));

/** Ca đầu vào kèm `expected` là kết quả của Postman. `recorder` là file chạy một ca trong tiến trình con. */
export function run(test, recorder = RECORDER) {
  return new Promise((done, fail) => {
    const child = fork(recorder, { stdio: ['ignore', 'ignore', 'pipe', 'ipc'], env: ENV, timeout: LIMIT, killSignal: 'SIGKILL' });
    let errors = '';
    child.stderr.on('data', (text) => {
      errors += text;
    });
    child.on('message', done);
    // Đã có kết quả thì lời gọi fail này không còn tác dụng.
    child.on('close', (code, signal) => {
      const reason = /^.*Error\b.*$/m.exec(errors)?.[0] ?? errors.trim().slice(-300);
      fail(new Error(`${test.name}: Postman ${signal ? 'không chạy xong' : `thoát ${code}`}. ${reason}`));
    });
    child.send(test);
  });
}

/** Kết quả của `one` với từng phần tử theo đúng thứ tự, dạng của Promise.allSettled. */
export async function runAll(list, one = (item) => run(item)) {
  const results = [];
  const waiting = list.entries();
  const work = async () => {
    for (const [at, item] of waiting) [results[at]] = await Promise.allSettled([one(item)]);
  };
  await Promise.all(Array.from({ length: AT_ONCE }, work));
  return results;
}
