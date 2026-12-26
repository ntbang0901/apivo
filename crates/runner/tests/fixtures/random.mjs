// Sinh collection ngẫu nhiên, chạy bằng postman-runtime rồi ghi kết quả, để tìm chỗ khác Postman mà người viết ca
// không nghĩ ra.
//
// Cách dùng:
//   ORACLE=<như generate.mjs> node random.mjs <thư mục ra> <hạt giống> <số ca>
//   S1POST_CASES=<đường dẫn đầy đủ tới thư mục ra> cargo test -p s1post-runner --test postman cases_from -- --ignored
//
// Lệnh đầu ghi <thư mục ra>/random-<hạt giống>.json, cùng dạng với expected/. Cùng hạt giống thì ra cùng ca; số ca lớn
// hơn chỉ nối thêm vào cuối. Mỗi ca mở vài cổng, và máy còn giữ cổng một lúc sau khi đóng, nên chạy từng lô vài trăm ca
// và không chạy nhiều lô cùng lúc: hết cổng thì ca nào cũng đỏ vì lỗi kết nối.
//
// Những chỗ cố ý khác trong docs/technical/khac-postman.md được tránh ngay khi sinh. Vì vậy ca đỏ là lỗi của s1post,
// hoặc là một dòng còn thiếu trong tài liệu đó. Thu nhỏ một ca đỏ về ca bé nhất còn đỏ:
//   ORACLE=<như trên> node random/shrink.mjs <thư mục ra>/random-<hạt giống>.json '<tên ca>' ['<chữ>']
//
// <chữ> là một đoạn phải còn thấy ở chỗ khác nhau, để việc thu nhỏ không trượt sang nguyên nhân khác của cùng ca đó.
// Ca in ra chép được vào cases/. Khi một nguyên nhân chưa được sửa, tạm bỏ nó khỏi các bảng trong random/ để tìm tiếp
// nguyên nhân khác.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { runAll } from './postman.mjs';
import { makeCase } from './random/case.mjs';

const [folder, seed, count] = process.argv.slice(2);
if (!folder || !seed || !(count > 0)) throw new Error('cách dùng: node random.mjs <thư mục ra> <hạt giống> <số ca>');
const cases = Array.from({ length: Number(count) }, (_, at) => makeCase(seed, at));
const settled = await runAll(cases);
const results = settled.filter(({ status }) => status === 'fulfilled').map(({ value }) => value);
for (const { reason } of settled.filter(({ status }) => status === 'rejected')) console.error(`  không ghi được ca ${reason.message}`);
mkdirSync(folder, { recursive: true });
writeFileSync(join(folder, `random-${seed}.json`), `[\n${results.map((result) => JSON.stringify(result)).join(',\n')}\n]\n`);
console.log(`${seed}: ${results.length} ca`);
