// Runs cases with postman-runtime, one process each: a case that crashes the runtime drags no other, and earlier cases
// leave nothing for later ones.
import { fork } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const AT_ONCE = 6;
const LIMIT = 90_000;
/** A fixed language, so toLocaleString() does not follow the machine regenerating. */
const ENV = { ...process.env, LC_ALL: 'en_US.UTF-8' };
const RECORDER = fileURLToPath(new URL('./recorder.mjs', import.meta.url));

/** A case's input with `expected`, the runtime's result. `recorder` is the file running one case in a child process. */
export function run(test, recorder = RECORDER) {
  return new Promise((done, fail) => {
    const child = fork(recorder, { stdio: ['ignore', 'ignore', 'pipe', 'ipc'], env: ENV, timeout: LIMIT, killSignal: 'SIGKILL' });
    let errors = '';
    child.stderr.on('data', (text) => {
      errors += text;
    });
    child.on('message', done);
    // With a result already, this fail call has no effect.
    child.on('close', (code, signal) => {
      const reason = /^.*Error\b.*$/m.exec(errors)?.[0] ?? errors.trim().slice(-300);
      fail(new Error(`${test.name}: Postman ${signal ? 'không chạy xong' : `thoát ${code}`}. ${reason}`));
    });
    child.send(test);
  });
}

/** Results of `one` for each element in order, shaped like Promise.allSettled. */
export async function runAll(list, one = (item) => run(item)) {
  const results = [];
  const waiting = list.entries();
  const work = async () => {
    for (const [at, item] of waiting) [results[at]] = await Promise.allSettled([one(item)]);
  };
  await Promise.all(Array.from({ length: AT_ONCE }, work));
  return results;
}
