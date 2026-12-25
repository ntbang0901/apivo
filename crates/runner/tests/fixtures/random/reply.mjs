// Câu trả lời của server cho những đường dẫn cố định /r0, /r1...
import { brotliCompressSync, deflateSync, gzipSync } from 'node:zlib';

const COOKIES = [
  'c1=v1', 'c2=a%20b; Path=/', 'c3="co nhay"', 'c4=x=y; HttpOnly', 'c5=1; Path=/r1', 'c1=; Max-Age=0', 'c6=1; Max-Age=3600',
  'c7=1; Expires=Fri, 31 Dec 2100 23:59:59 GMT', 'c8', 'c2=lan2; SameSite=Lax', 'c9=1; Domain=127.0.0.1',
];
const JSONS = [{ a: 1 }, { a: { b: [1, 2] } }, [], [1, 'ổ', null], 'chữ', 0, null, { method: 'GET', a: '1' }];
const TEXTS = [
  'chữ', 'a=1', '', '<html><body>ổ</body></html>', '<?xml version="1.0"?><a><b>1</b></a>', '{"a": 1', '\ufeff{"a": 1}',
  ' {"a":1,"a":2} ', 'a\r\nb\u0000',
];
const TYPES = [
  'application/json', 'application/json; charset=utf-8', 'text/plain', 'text/html; charset=utf-8', 'application/xml',
  'application/octet-stream', 'text/html; charset=iso-8859-1', 'application/vnd.api+json', 'text/csv', 'image/png',
];
const PACKED = { gzip: gzipSync, br: brotliCompressSync, deflate: deflateSync };

export const isRedirect = ({ status }) => status > 300 && status < 400;

/** `paths` là mọi đường dẫn có câu trả lời riêng, để redirect có chỗ mà tới. */
export function reply(r, { paths, plainUrls }) {
  const headers = [
    ...r.list(0, 1, () => ['Content-Type', r.pick(TYPES)]),
    ...(r.chance(0.2) ? [['X-R', r.pick(['1', 'a, b', ''])]] : []),
    ...r.list(0, 2, () => ['Set-Cookie', r.pick(COOKIES)]),
  ];
  if (r.chance(0.2)) {
    const to = r.pick(paths);
    const places = [to, `__BASE__${to}`, to.slice(1), `${to}?lai=1`, '?lai=1', '/khac/duong?x=%20', './r0', plainUrls ? '/a' : '/a b'];
    const location = ['Location', r.pick(places)];
    return { status: r.pick([301, 302, 303, 307, 308]), headers: [...headers, location], body: r.pick(['', 'chuyển']) };
  }
  if (r.chance(0.05)) return { status: 204, headers };
  const status = r.oneOf([[6, 200], [1, 201], [1, 400], [1, 401], [1, 404], [1, 500]]);
  const body = r.chance(0.6) ? JSON.stringify(r.pick(JSONS)) : r.pick(TEXTS);
  const packed = r.maybe(0.1, () => r.pick(Object.keys(PACKED)));
  const content = packed
    ? { headers: [...headers, ['Content-Encoding', packed]], bodyBase64: PACKED[packed](body).toString('base64') }
    : { headers, body };
  return { status, ...r.maybe(0.05, () => ({ reason: 'Ly do rieng' })), ...content };
}
