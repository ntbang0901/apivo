// Gói lại các thư viện mà script gọi bằng require(), ghi vào js/vendor cùng file giấy phép.
// Cách dùng: cd crates/script/js && npm ci && node build.mjs
import { build } from 'esbuild';
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(fileURLToPath(import.meta.url));
const out = join(root, 'vendor');

// Tên file trong js/vendor -> tên gói để require.
const libraries = {
  ajv: 'ajv',
  backbone: 'backbone',
  chai: 'chai',
  cheerio: 'cheerio',
  'crypto-js': 'crypto-js',
  'csv-parse': 'csv-parse/lib/sync',
  lodash: 'lodash',
  lodash3: 'lodash3',
  moment: 'moment',
  tv4: 'tv4',
  xml2js: 'xml2js',
};

// Chỉ các gói này cần `process` và `Buffer`. Chèn vào mọi gói thì mỗi gói nặng thêm khoảng 30 KB.
const nodeOnly = new Set(['cheerio', 'csv-parse', 'xml2js']);

const alias = {
  buffer: 'buffer/',
  events: 'events/',
  // Bản cho Node lấy hàm từ `util`, mà `util` ở đây lại lấy từ chính gói này nên ra object rỗng.
  inherits: 'inherits/inherits_browser.js',
  stream: 'stream-browserify',
  string_decoder: 'string_decoder/',
  timers: join(root, 'shims/timers.js'),
  util: 'util/',
};

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const bundled = new Set();
for (const [file, name] of Object.entries(libraries)) {
  const result = await build({
    stdin: { contents: `module.exports = require(${JSON.stringify(name)});`, resolveDir: root },
    bundle: true,
    format: 'cjs',
    platform: 'neutral',
    mainFields: ['main'],
    minify: true,
    target: 'es2020',
    outfile: join(out, `${file}.js`),
    alias,
    inject: nodeOnly.has(file) ? [join(root, 'shims/globals.js')] : [],
    // Backbone hỏi jQuery trong try/catch, thiếu cũng chạy được. underscore được cấp bằng lodash.
    external: ['jquery', 'underscore'],
    define: { 'process.env.NODE_ENV': '"production"', global: 'globalThis' },
    legalComments: 'none',
    metafile: true,
    logLevel: 'error',
  });
  const [output] = Object.values(result.metafile.outputs);
  for (const [input, { bytesInOutput }] of Object.entries(output.inputs)) {
    const home = input.match(/^.*node_modules\/(?:@[^/]+\/)?[^/]+/)?.[0];
    // esbuild vẫn liệt kê file đã nạp nhưng không giữ lại dòng nào.
    if (home && bytesInOutput) bundled.add(home);
  }
}

// Các gói này ghi "BSD-like" hoặc bỏ trống trong package.json, nhưng file LICENSE của chúng đúng là BSD-2-Clause.
const readByHand = { 'css-select': 'BSD-2-Clause', 'css-what': 'BSD-2-Clause', domutils: 'BSD-2-Clause' };
const allowed = /^(MIT|ISC|BSD-[23]-Clause|Apache-2\.0|0BSD|Unlicense|Public Domain)/;
const notices = [...bundled].sort().map((dir) => {
  const home = join(root, dir);
  const { name, version, license, licenses } = JSON.parse(readFileSync(join(home, 'package.json'), 'utf8'));
  const kind = readByHand[name] ?? [license ?? licenses].flat().map((l) => l?.type ?? l).join(' OR ');
  if (!allowed.test(kind ?? '')) throw new Error(`${name}@${version}: giấy phép "${kind}" không nằm trong danh sách cho phép`);
  const file = readdirSync(home).find((f) => /^(licen[cs]e|copying)/i.test(f)) ?? readdirSync(home).find((f) => /^readme/i.test(f));
  let text = file ? readFileSync(join(home, file), 'utf8').trim() : '(gói không kèm file giấy phép)';
  if (/^readme/i.test(file ?? '')) text = text.slice(Math.max(0, text.search(/^#*\s*licen[cs]e/im)));
  return `## ${name} ${version}\n\nGiấy phép: ${kind}\n\n${text}\n`;
});
writeFileSync(
  join(out, 'LICENSES.md'),
  `# Giấy phép của các thư viện trong thư mục này\n\nFile này do build.mjs sinh ra.\n\n${notices.join('\n')}`,
);
console.log(`Đã gói ${Object.keys(libraries).length} thư viện, ${bundled.size} gói npm.`);
