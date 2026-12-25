// Nhận response: giải nén, response không có body, dòng đầu và header lạ, phiên bản HTTP.
import { brotliCompressSync, deflateRawSync, deflateSync, gzipSync, zstdCompressSync } from 'node:zlib';
import { script } from '../helpers.mjs';

const show = script(
  'test',
  "console.log(pm.info.requestName, pm.response.code, pm.response.reason(), pm.response.headers.get('Content-Encoding'), pm.response.text());",
);
const run = (replies, own = {}, ...event) => ({
  replies: Object.fromEntries(Object.entries(replies).map(([name, reply]) => [`/${encodeURIComponent(name)}`, reply])),
  collection: {
    event: event.length ? event : [show],
    item: Object.keys(replies).map((name) => ({ name, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}`, ...own } })),
  },
});

const text = JSON.stringify({ lời: 'xin chào', list: Array(8).fill('lặp lại') });
const packed = (encoding, bytes) => ({
  headers: [
    ['Content-Type', 'application/json'],
    ['Content-Encoding', encoding],
  ],
  bodyBase64: Buffer.from(bytes).toString('base64'),
});
const plain = (reason, reply) => ({ ...reply, reason });

export default [
  {
    name: 'giải nén gzip, deflate, deflate thô, br; identity và kiểu nén lạ thì để nguyên',
    ...run({
      gzip: packed('gzip', gzipSync(text)),
      hoa: packed('GZIP', gzipSync(text)),
      deflate: packed('deflate', deflateSync(text)),
      'deflate-tho': packed('deflate', deflateRawSync(text)),
      br: packed('br', brotliCompressSync(text)),
      identity: packed('identity', text),
      la: packed('la', text),
    }),
  },
  {
    name: 'giải nén cả x-gzip, zstd và nén nhiều lớp',
    why: 'Postman trả byte còn nén, script không đọc được gì',
    ours: ({ console }) =>
      console.forEach((line) => {
        line[5] = text;
      }),
    ...run({
      'x-gzip': packed('x-gzip', gzipSync(text)),
      zstd: packed('zstd', zstdCompressSync(text)),
      'hai lớp': packed('gzip, br', brotliCompressSync(gzipSync(text))),
    }),
  },
  {
    name: 'khai là nén nhưng body không nén',
    why: 'Postman bỏ cả response. Trả byte gốc kèm lời báo thì người dùng còn thấy server gửi gì',
    ours: (result) => {
      result.networkErrors = [];
      result.scriptErrors = [];
      result.console = ['gzip', 'deflate', 'br'].map((name) => ['log', name, 200, 'OK', name, text]);
    },
    ...run({ gzip: packed('gzip', text), deflate: packed('deflate', text), br: packed('br', text) }),
  },
  { name: 'gzip với body rỗng', ...run({ gzip: packed('gzip', ''), deflate: packed('deflate', '') }) },
  {
    name: 'HEAD: có header, không có body',
    ...run(
      { a: { headers: [['Content-Type', 'application/json']], body: text }, b: { status: 404, body: 'không có' }, c: packed('gzip', gzipSync(text)) },
      { method: 'HEAD' },
    ),
  },
  {
    name: '204, 205, 304 và body rỗng',
    ...run({
      204: { status: 204 },
      205: { status: 205, reason: 'Reset Content' },
      304: { status: 304, reason: 'Not Modified', headers: [['ETag', '"1"']] },
      rong: {},
    }),
  },
  {
    name: 'lý do tự đặt và mã không chuẩn',
    ...run({
      a: plain('Rat Tot', {}),
      b: plain('Khong Duoc', { status: 400, body: '{"loi":1}' }),
      c: plain('La', { status: 299 }),
      d: plain('Qua Xa', { status: 599 }),
      e: plain('Ngoai Le', { status: 799 }),
    }),
  },
  {
    name: 'server đóng kết nối ngay sau response thì request sau vẫn gửi được',
    replies: { '/a': { body: 'xong', close: true }, '/b': { headers: [['Connection', 'close']], body: 'xong', close: true } },
    collection: {
      event: [show],
      item: ['GET', 'POST', 'GET', 'PUT'].map((method, at) => ({
        name: `${at} ${method}`,
        request: { method, url: at < 2 ? '__BASE__/a' : '__BASE__/b', body: { mode: 'raw', raw: 'x' } },
      })),
    },
  },
  {
    name: 'header trùng tên, header trống, header dài',
    ...run(
      {
        a: {
          headers: [
            ['X-Lap', '1'],
            ['X-Khac', 'a'],
            ['x-lap', '2'],
            ['X-Trong', ''],
            ['X-Dai', 'd'.repeat(9000)],
          ],
          body: 'x',
        },
      },
      {},
      script(
        'test',
        'const { headers } = pm.response;',
        "console.log(headers.filter((h) => /^x-/i.test(h.key)).map((h) => [h.key, h.value.length]), headers.get('X-Lap'), headers.one('x-lap').value, headers.has('X-Trong'), headers.get('X-Trong'), headers.get('khong'));",
      ),
    ),
  },
  {
    name: 'header viết thẳng tiếng Việt',
    why: 'Postman đọc theo Latin-1 nên vỡ chữ',
    ours: ({ console }) => {
      console[0][1] = 'tên tệp.txt';
    },
    ...run({ a: { headers: [['X-Ten', 'tên tệp.txt']], body: 'x' } }, {}, script('test', "console.log(pm.response.headers.get('X-Ten'));")),
  },
  {
    name: 'Content-Length lặp lại, hoặc đi cùng Transfer-Encoding',
    why: 'Postman bỏ cả response. RFC 9112 mục 6.3 cho nhận khi các số giống hệt nhau, và cho Transfer-Encoding thắng',
    ours: (result) => {
      result.networkErrors = [];
      result.scriptErrors = [];
      result.console = ['lap', 'chunked'].map((name) => ['log', name, 200, 'OK', 'undefined', 'xin chao']);
    },
    ...run({
      lap: { headers: [['Content-Length', '8']], body: 'xin chao' },
      chunked: { headers: [['Transfer-Encoding', 'chunked']], body: '3\r\nxin\r\n5\r\n chao\r\n0\r\n\r\n' },
    }),
  },
  {
    name: 'địa chỉ tuyệt đối trong body dùng được cho request sau',
    replies: { '/trang-1': { headers: [['Content-Type', 'application/json']], body: { next: '__BASE__/trang-2?x=1' } } },
    collection: {
      item: [
        { name: 'trang-1', event: [script('test', "pm.environment.set('next', pm.response.json().next); console.log(pm.response.json().next);")], request: '__BASE__/trang-1' },
        { name: 'trang-2', request: '{{next}}' },
      ],
    },
  },
];
