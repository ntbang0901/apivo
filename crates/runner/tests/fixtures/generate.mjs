// Chạy các collection trong cases/ bằng postman-runtime rồi ghi kết quả vào expected/. cargo test chỉ đọc
// expected/, không cần Node.
//
// Cách dùng: ở một thư mục tạm, chạy `npm install postman-runtime@7.57.0 postman-collection@5.3.1`, rồi
//   ORACLE=<thư mục tạm đó> node generate.mjs [tên nhóm...]
//
// Mỗi file trong cases/ xuất một mảng các trường hợp. Chữ "__BASE__" ở bất kỳ đâu là địa chỉ của server ghi lại
// request. Các khóa của một trường hợp:
//   name, collection   collection dạng v2.1
//   environment, globals   object, hoặc mảng {key, value, disabled}
//   data, iterations   các dòng dữ liệu và số vòng lặp
//   settings           cài đặt cho cả lần chạy, cùng tên khóa với protocolProfileBehavior
//   stopOnFailure
//   files              {tên: nội dung}, đặt trong thư mục làm việc
//   replies            {đường dẫn: câu trả lời, hoặc mảng để trả lần lượt}. Câu trả lời là
//                      {status, reason, headers: [[tên, giá trị]], body | bodyBase64, delay, close}.
//                      Đường dẫn không có trong bảng thì server kể lại request bằng JSON.
//   ours, why          hàm sửa kết quả của Postman thành kết quả mà s1post cố ý làm khác, và lý do. Phần bị sửa vẫn
//                      được giữ nguyên bản ở "postman".
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { run } from './postman.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const only = process.argv.slice(2);
mkdirSync(join(here, 'expected'), { recursive: true });
for (const file of readdirSync(join(here, 'cases')).sort()) {
  const group = file.replace(/\.mjs$/, '');
  if (only.length && !only.includes(group)) continue;
  const { default: cases } = await import(join(here, 'cases', file));
  const results = [];
  for (const test of cases) results.push(await record(test));
  writeFileSync(join(here, 'expected', `${group}.json`), `${pretty(results)}\n`);
  console.log(`${group}: ${results.length}`);
}
process.exit(0);

async function record({ ours, why, ...test }) {
  const out = await run(test);
  if (!ours) return out;
  if (!why) throw new Error(`${test.name}: có "ours" thì phải có "why"`);
  const expected = structuredClone(out.expected);
  ours(expected);
  const changed = Object.entries(out.expected).filter(([part, value]) => JSON.stringify(value) !== JSON.stringify(expected[part]));
  if (!changed.length) throw new Error(`${test.name}: "ours" không khác gì Postman`);
  return { ...out, expected, why, postman: Object.fromEntries(changed) };
}

/** JSON xuống dòng khi quá dài, để file vừa ngắn vừa xem được thay đổi bằng git diff. */
function pretty(value, indent = '') {
  const flat = JSON.stringify(value);
  if (flat.length + indent.length <= 120 || typeof value !== 'object') return flat;
  const inner = `${indent} `;
  const isList = Array.isArray(value);
  const rows = isList ? value.map((item) => pretty(item, inner)) : Object.entries(value).map(([key, item]) => `${JSON.stringify(key)}: ${pretty(item, inner)}`);
  const [open, close] = isList ? '[]' : '{}';
  return `${open}\n${inner}${rows.join(`,\n${inner}`)}\n${indent}${close}`;
}
