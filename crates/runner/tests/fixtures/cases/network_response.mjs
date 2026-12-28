// Receiving responses: decompression, bodyless responses, unusual status lines and headers, HTTP versions.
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
    name: 'decompresses gzip, deflate, raw deflate, br; identity and unknown encodings are left alone',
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
    name: 'decompresses x-gzip, zstd and stacked encodings too',
    why: 'Postman returns compressed bytes, which scripts cannot read',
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
    name: 'declared compressed but the body is not',
    why: 'Postman drops the whole response. Returning the raw bytes with a note still shows what the server sent',
    ours: (result) => {
      result.networkErrors = [];
      result.scriptErrors = [];
      result.console = ['gzip', 'deflate', 'br'].map((name) => ['log', name, 200, 'OK', name, text]);
    },
    ...run({ gzip: packed('gzip', text), deflate: packed('deflate', text), br: packed('br', text) }),
  },
  { name: 'gzip with an empty body', ...run({ gzip: packed('gzip', ''), deflate: packed('deflate', '') }) },
  {
    name: 'HEAD: headers, no body',
    ...run(
      { a: { headers: [['Content-Type', 'application/json']], body: text }, b: { status: 404, body: 'không có' }, c: packed('gzip', gzipSync(text)) },
      { method: 'HEAD' },
    ),
  },
  {
    name: '204, 205, 304 and empty bodies',
    ...run({
      204: { status: 204 },
      205: { status: 205, reason: 'Reset Content' },
      304: { status: 304, reason: 'Not Modified', headers: [['ETag', '"1"']] },
      rong: {},
    }),
  },
  {
    name: 'custom reason phrases and non-standard codes',
    ...run({
      a: plain('Rat Tot', {}),
      b: plain('Khong Duoc', { status: 400, body: '{"loi":1}' }),
      c: plain('La', { status: 299 }),
      d: plain('Qua Xa', { status: 599 }),
      e: plain('Ngoai Le', { status: 799 }),
    }),
  },
  {
    name: 'the server closes right after the response and the next request still sends',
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
    name: 'repeated, empty and long headers',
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
    name: 'headers written directly in Vietnamese',
    why: 'Postman reads Latin-1 and garbles the text',
    ours: ({ console }) => {
      console[0][1] = 'tên tệp.txt';
    },
    ...run({ a: { headers: [['X-Ten', 'tên tệp.txt']], body: 'x' } }, {}, script('test', "console.log(pm.response.headers.get('X-Ten'));")),
  },
  {
    name: 'repeated Content-Length, or together with Transfer-Encoding',
    why: 'Postman drops the whole response. RFC 9112 section 6.3 allows identical numbers and lets Transfer-Encoding win',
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
    name: 'an absolute address in the body works for the next request',
    replies: { '/trang-1': { headers: [['Content-Type', 'application/json']], body: { next: '__BASE__/trang-2?x=1' } } },
    collection: {
      item: [
        { name: 'trang-1', event: [script('test', "pm.environment.set('next', pm.response.json().next); console.log(pm.response.json().next);")], request: '__BASE__/trang-1' },
        { name: 'trang-2', request: '{{next}}' },
      ],
    },
  },
];
