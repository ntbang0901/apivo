// Thu nhỏ một ca đỏ. Mỗi lần thử bỏ một phần của ca rồi chạy lại cả hai bên; bản nào vẫn khác Postman ở cùng chỗ thì
// giữ, tới khi không bỏ thêm được gì. Bản cuối in ra màn hình, chép vào cases/ được.
//
//   ORACLE=<như generate.mjs> node shrink.mjs <file .json> <tên ca> [chữ phải còn thấy ở chỗ khác nhau]
//
// Một ca hay có nhiều nguyên nhân. Đối số thứ ba giữ cho việc thu nhỏ không trượt sang nguyên nhân khác.
// S1POST_TEST là đường dẫn file test đã build; không đặt thì gọi cargo, chậm hơn.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { runAll } from '../postman.mjs';

const AT_ONCE = 24;
// Bỏ các khóa này thì ca thành sai dạng, hoặc rơi vào một chỗ cố ý khác Postman.
const KEPT_KEYS = new Set(['name', 'key', 'value', 'type', 'src', 'mode', 'host', 'raw', 'listen', 'script', 'exec', 'request', 'url', 'item', 'collection']);
// Cắt chữ trong script thì ra lỗi cú pháp, mà câu lỗi cú pháp của hai bên vốn khác nhau.
const KEPT_TEXTS = new Set(['name', 'type', 'mode', 'listen', 'exec', 'method', 'language', 'bodyBase64']);

function* smaller(value, key) {
  if (key === 'headers' && typeof value?.[0] === 'string') {
    // Cặp [tên, giá trị] của header trong câu trả lời.
    for (const less of smaller(value[1], 'value')) yield [value[0], less];
  } else if (Array.isArray(value)) {
    for (let size = value.length; size > 0; size >>= 1) {
      for (let at = 0; at < value.length; at += size) yield value.toSpliced(at, size);
    }
    for (const [at, child] of value.entries()) {
      if (Array.isArray(child?.item)) yield value.toSpliced(at, 1, ...child.item);
      for (const less of smaller(child, key)) yield value.with(at, less);
    }
  } else if (value !== null && typeof value === 'object') {
    for (const name of Object.keys(value)) {
      const { [name]: child, ...rest } = value;
      if (!KEPT_KEYS.has(name)) yield rest;
      for (const less of smaller(child, name)) yield { ...value, [name]: less };
    }
  } else if (typeof value === 'string' && !KEPT_TEXTS.has(key)) {
    const parts = value.match(/__BASE__|\{\{[^{}]*\}\}|\w+:\/\/|%[0-9A-F]{2}|[\p{L}\p{N}_]+|[^]/gu) ?? [];
    for (let size = parts.length; size > 0; size >>= 1) {
      for (let at = 0; at < parts.length; at += size) {
        if (!/__BASE__|\{\{base\}\}/.test(parts.slice(at, at + size))) yield parts.toSpliced(at, size).join('');
      }
    }
  }
}

/** Chỗ khác nhau của từng ca: [{path, text}]. */
async function differences(cases) {
  const folder = mkdtempSync(join(tmpdir(), 'shrink-'));
  const file = join(folder, 'cases.json');
  // Cách bỏ nào làm Postman sập thì không so được, coi như không giữ.
  const settled = await runAll(cases.map((test, at) => ({ ...test, name: String(at) })));
  const results = settled.filter(({ status }) => status === 'fulfilled').map(({ value }) => value);
  if (!results.length) return cases.map(() => []);
  writeFileSync(file, JSON.stringify(results));
  const built = process.env.S1POST_TEST;
  const [command, ...args] = built ? [built, 'cases_from', '--ignored'] : ['cargo', 'test', '-p', 's1post-runner', '--test', 'postman', 'cases_from', '--', '--ignored'];
  const { stdout } = spawnSync(command, args, { env: { ...process.env, S1POST_CASES: file }, maxBuffer: 2 ** 30, encoding: 'utf8' });
  rmSync(folder, { recursive: true });
  if (!/^test result: ok|chỗ khác Postman/m.test(stdout)) {
    // Một ca làm sập bộ so thì cả lô mất kết quả, nên tìm xem là ca nào.
    if (cases.length === 1) return [[{ path: 'sập', text: stdout }]];
    const alone = [];
    for (const test of cases) alone.push(...(await differences([test])));
    return alone;
  }
  const found = cases.map(() => []);
  for (const [, at, path, postman, ours] of stdout.matchAll(/^"(\d+)": (\S+)\n  Postman: (.*)\n  ta: {6}(.*)$/gm)) {
    found[at].push({ path: path.replace(/\d+/g, ''), text: `${path}\n  Postman: ${postman}\n  ta:      ${ours}` });
  }
  return found;
}

const [file, name, wanted = ''] = process.argv.slice(2);
const chosen = JSON.parse(readFileSync(file, 'utf8')).find((test) => test.name === name);
if (!chosen) throw new Error(`không có ca "${name}" trong ${file}`);
const { expected, why, postman, warnings, ...input } = chosen;
const [first] = await differences([input]);
const target = first.find(({ text }) => text.includes(wanted));
if (!target) throw new Error('ca này không khác Postman ở chỗ cần tìm');
// Collection không còn request nào thì s1post từ chối chạy; danh sách câu trả lời rỗng thì server không biết trả gì.
const canRun = ({ collection, replies = {} }) => JSON.stringify(collection).includes('"request":') && !Object.values(replies).some((list) => list.length === 0);
const isRed = (found) => found.some(({ path, text }) => path === target.path && text.includes(wanted));

let best = input;
for (let from = 0, improved = false; ; ) {
  const tries = [...smaller(best)].filter(canRun);
  if (from >= tries.length) {
    if (!improved) break;
    [from, improved] = [0, false];
    continue;
  }
  const batch = tries.slice(from, from + AT_ONCE);
  const red = (await differences(batch)).findIndex(isRed);
  // Các cách bỏ đứng trước đã thử rồi, nên đi tiếp từ đây; hết lượt mới quay lại từ đầu.
  from += red < 0 ? batch.length : red;
  if (red >= 0) [best, improved] = [batch[red], true];
}
const [last] = await differences([best]);
console.log(JSON.stringify(best, null, 1));
console.log(last.map(({ text }) => text).join('\n'));
