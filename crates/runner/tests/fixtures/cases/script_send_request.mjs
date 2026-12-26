// pm.sendRequest: mọi cách gọi, mọi kiểu header và body, kết quả nhận về, lỗi mạng, và dùng kết quả cho request chính.
import { script, setBody } from '../helpers.mjs';

const base = "const base = pm.environment.get('base');";
const get = (name, listen, code, request = `{{base}}/${name}`) => ({ name, event: [script(listen, base, ...[code].flat())], request });
const before = (code) => get('chinh', 'prerequest', code, '{{base}}/chinh?t={{token}}');
const environment = { base: '__BASE__', x: 'gia-tri' };
/** Gửi lần lượt bằng callback, vì Newman 6.2.3 chưa có await nên không đối chiếu được. */
const chain = (...requests) => before(`const list = [${requests.join(', ')}]; const next = () => { if (list.length) pm.sendRequest(list.shift(), next); }; next();`);
const token = { '/token': { headers: [['Content-Type', 'application/json']], body: '{"token":"abc"}' } };
const refused = 'http://127.0.0.1:1/';

export default [
  {
    name: 'lấy token trước khi gửi: callback, await, then, hàm async không ai chờ',
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
    environment,
    collection: {
      item: [
        before("pm.sendRequest({ url: base + '/token', method: 'POST', body: { mode: 'raw', raw: 'user=an' } }, (error, response) => { pm.environment.set('token', response.json().token + 1); });"),
        before("const response = await pm.sendRequest(base + '/token'); pm.environment.set('token', response.json().token + 2);"),
        before("pm.sendRequest(base + '/token').then((response) => pm.environment.set('token', response.json().token + 3)).finally(() => console.log('xong'));"),
        before("(async () => { const response = await pm.sendRequest(base + '/token'); pm.variables.set('token', response.json().token + 4); })();"),
      ],
    },
    replies: token,
  },
  {
    name: 'nhiều request nối tiếp bằng callback lồng nhau, và nhiều request cùng lúc',
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
    environment,
    collection: {
      item: [
        before("pm.sendRequest(base + '/1', () => { pm.sendRequest(base + '/2', () => { pm.sendRequest(base + '/3', () => pm.environment.set('token', 'sau 3')); }); });"),
        before([
          "const all = await Promise.all([1, 2, 3].map(() => pm.sendRequest(base + '/chung')));",
          "pm.environment.set('token', all.map((response) => response.code).join());",
        ]),
        before(["let left = 3; for (let i = 0; i < 3; i++) pm.sendRequest(base + '/chung', () => { left -= 1; if (!left) pm.environment.set('token', 'đủ 3'); });"]),
      ],
    },
  },
  {
    name: 'không thay biến và không nhận auth của collection, nhưng replaceIn thì được',
    environment,
    collection: {
      auth: { type: 'bearer', bearer: [{ key: 'token', value: 'chung' }] },
      item: [
        before([
          "const raw = { url: base + '/s?v={{x}}', method: 'POST', header: [{ key: 'X-A', value: '{{x}}' }], body: { mode: 'raw', raw: '{{x}}' } };",
          'pm.sendRequest(raw, () => pm.sendRequest(JSON.parse(pm.variables.replaceIn(JSON.stringify(raw)))));',
        ]),
      ],
    },
  },
  {
    name: 'header viết bằng chuỗi, mảng, object, và khóa headers viết nhầm',
    environment,
    collection: {
      item: [
        chain(
          "{ url: base + '/h', header: 'X-A: 1' }",
          "{ url: base + '/h', header: ['X-A: 1', 'X-B: 2'] }",
          "{ url: base + '/h', header: { 'X-A': '1', 'x-b': 'hai' } }",
          "{ url: base + '/h', header: [{ key: 'X-A', value: '1', disabled: true }, { key: 'X-B', value: 2 }] }",
          "{ url: base + '/h', headers: { 'X-A': '1' } }",
        ),
      ],
    },
  },
  {
    name: 'body từng kiểu, có và không có Content-Type',
    environment,
    collection: {
      item: [
        chain(
          ...[
            "body: { mode: 'raw', raw: 'chữ' }",
            "body: { mode: 'raw', raw: { a: 1 } }",
            "body: { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } }",
            "body: { mode: 'raw', raw: JSON.stringify({ a: 1 }) }, header: { 'Content-Type': 'application/json' }",
            "body: { mode: 'urlencoded', urlencoded: [{ key: 'a', value: '1 2' }, { key: 'b', value: 'ổ' }, { key: 'c', value: '3', disabled: true }] }",
            "body: { mode: 'urlencoded', urlencoded: 'a=1&b=2' }",
            "body: { mode: 'formdata', formdata: [{ key: 'a', value: '1' }, { key: 'b', value: 'ổ', type: 'text' }] }",
            "body: { mode: 'graphql', graphql: { query: '{ a }', variables: { b: 1 } } }",
            'body: JSON.stringify({ a: 1 })',
            'body: undefined',
          ].map((part) => `{ url: base + '/b', method: 'POST', ${part} }`),
        ),
      ],
    },
  },
  {
    name: 'urlencoded viết bằng object thường',
    why: 'Postman gửi "undefined=", mất hết dữ liệu mà không báo',
    ours: ({ requests }) => setBody(requests[0], 'a=1&b=x'),
    environment,
    collection: {
      item: [chain("{ url: base + '/b', method: 'POST', body: { mode: 'urlencoded', urlencoded: { a: 1, b: 'x' } } }")],
    },
  },
  {
    name: 'không gửi được file: ô file bị bỏ, ô chữ vẫn gửi',
    why: 'Postman ghi lời báo vào console của script; s1post báo bằng cảnh báo của lần chạy',
    ours: (expected) => {
      expected.console = [];
    },
    environment,
    files: { 'a.txt': 'x' },
    collection: {
      item: [
        chain(
          "{ url: base + '/f', method: 'POST', body: { mode: 'formdata', formdata: [{ key: 'f', type: 'file', src: 'a.txt' }, { key: 'x', value: '1', type: 'text' }] } }",
          "{ url: base + '/f', method: 'POST', body: { mode: 'file', file: { src: 'a.txt' } } }",
        ),
      ],
    },
  },
  {
    name: 'method, url dạng object, url có chữ có dấu, sdk.Request, auth riêng',
    environment,
    collection: {
      item: [
        chain(
          "{ url: base + '/1', method: 'put', body: { mode: 'raw', raw: 'x' } }",
          "{ url: base + '/2', method: 'GET', body: { mode: 'raw', raw: 'x' } }",
          "{ url: base + '/3', method: 'DELETE' }",
          "{ url: { protocol: 'http', host: '127.0.0.1', port: base.split(':')[2], path: '/4', query: [{ key: 'a', value: 'b c' }] } }",
          "base + '/đường dẫn?q=a b&r=ổ#h'",
          "new (require('postman-collection').Request)({ url: base + '/6', method: 'POST', header: [{ key: 'X-A', value: '1' }], body: { mode: 'raw', raw: 'r' } })",
          "{ url: base + '/7', auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] } }",
          "{ url: base + '/8', auth: { type: 'bearer', bearer: { token: 'dang-object' } } }",
          "{ url: base + '/9', auth: { type: 'apikey', apikey: [{ key: 'key', value: 'k' }, { key: 'value', value: 'v' }, { key: 'in', value: 'query' }] } }",
        ),
      ],
    },
  },
  {
    name: 'kết quả nhận về: mã, lý do, body, header, cookie; mã 500 không phải là lỗi',
    environment,
    collection: {
      item: [
        get('a', 'test', [
          "pm.sendRequest(base + '/r', (error, response, { cookies }) => {",
          "  console.log(error, response.code, response.status, response.reason(), response.text(), response.json().a, response.headers.get('x-a'), typeof response.responseTime, response.responseSize);",
          "  console.log(cookies.count(), cookies.get('sid'));",
          "  pm.test('trong callback', () => { pm.expect(response).to.have.status(500); pm.expect(response).to.have.header('X-A'); pm.expect(error).to.equal(null); });",
          '});',
        ]),
        get('b', 'test', "console.log(pm.cookies.get('sid'));"),
      ],
    },
    replies: { '/r': { status: 500, reason: 'Internal Server Error', headers: [['X-A', '1'], ['Content-Type', 'application/json'], ['Set-Cookie', 'sid=7; Path=/']], body: '{"a":"ổ"}' } },
  },
  {
    name: 'lỗi mạng: callback nhận lỗi, await ném lỗi bắt được, request chính vẫn gửi',
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
    environment,
    collection: {
      item: [
        before(`pm.sendRequest('${refused}', (error, response) => { console.log(error.code, error.name, typeof response); });`),
        before(`try { await pm.sendRequest('${refused}'); } catch (error) { console.log(error.code, error.name); }`),
        before(`pm.sendRequest('${refused}').then(() => console.log('không tới đây')).catch((error) => pm.environment.set('token', error.code));`),
      ],
    },
  },
];
