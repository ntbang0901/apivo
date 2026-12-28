// Receiving responses: decompression, bodyless responses, unusual status lines and headers, HTTP versions.
import { brotliCompressSync, gzipSync } from 'node:zlib';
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

export default [
  {
    name: 'responseSize is the body size after decompression',
    newman: 'Newman 6.2.3 reports br\'s compressed size as the decompressed size',
    ...run(
      { thuong: { body: text }, gzip: packed('gzip', gzipSync(text)), br: packed('br', brotliCompressSync(text)) },
      {},
      script('test', 'console.log(pm.info.requestName, pm.response.responseSize, pm.response.size().body);'),
    ),
  },
];
