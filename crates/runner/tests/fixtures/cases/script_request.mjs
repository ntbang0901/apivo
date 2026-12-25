// Script chạy trước khi gửi sửa url, query, header, method; request trên dây phải đúng như đã sửa.
import { script } from '../helpers.mjs';

const edit = (name, code, request) => ({ name, event: [script('prerequest', ...[code].flat())], request });
const url = (path, query = [], variable = []) => ({
  raw: `{{base}}/${path.join('/')}`,
  host: ['{{base}}'],
  path,
  query,
  variable,
});
const header = Object.entries({ 'X-One': '1', 'X-Two': '2', 'X-Three': '3' }).map(([key, value]) => ({ key, value }));
const environment = { base: '__BASE__', x: 'gia tri' };

export default [
  {
    name: 'gán cả url: chuỗi, chuỗi có biến, object, url của chính nó cộng thêm chữ',
    environment,
    collection: {
      item: [
        edit('chuỗi', "pm.request.url = '__BASE__/moi?a=1#cuoi';", '__BASE__/cu?b=2'),
        edit('biến', "pm.request.url = '{{base}}/moi/{{x}}?q={{x}}';", '__BASE__/cu?b=2'),
        edit(
          'object',
          "pm.request.url = { host: ['{{base}}'], path: ['a', ':id'], query: [{ key: 'q', value: '1' }, { key: 'tat', value: '2', disabled: true }], variable: [{ key: 'id', value: '7' }] };",
          '__BASE__/cu',
        ),
        edit('cộng', "pm.request.url = pm.request.url.toString() + '&them=1';", '{{base}}/cu?b={{x}}'),
        edit('update', "pm.request.url.update('{{base}}/moi?z=1');", '__BASE__/cu?b=2'),
        edit('replaceIn', "pm.request.url = pm.variables.replaceIn(pm.request.url.toString()).replace('cu', 'moi');", '{{base}}/cu/{{x}}'),
      ],
    },
  },
  {
    name: 'sửa từng phần của url: path, query, hash, biến đường dẫn',
    environment,
    collection: {
      item: [
        edit('path', "pm.request.url.path = ['p1', 'p2']; pm.request.url.path.push('p3');", '__BASE__/cu/di?a=1'),
        edit(
          'query',
          [
            'const { query } = pm.request.url;',
            "query.add({ key: 'n', value: 'a b' }); query.add('chu=1'); query.remove('a'); query.upsert({ key: 'c', value: '9' }); query.one('b').value = '{{x}}';",
          ],
          '__BASE__/a?a=1&b=2&c=3',
        ),
        edit('addQueryParams', "pm.request.addQueryParams('m=1&n={{x}}'); pm.request.url.addQueryParams([{ key: 'k', value: 'v' }]);", '__BASE__/a?a=1'),
        edit('removeQueryParams', "pm.request.removeQueryParams('a'); pm.request.url.removeQueryParams(['b']);", '__BASE__/a?a=1&b=2&c=3&a=4'),
        edit('query.clear', 'pm.request.url.query.clear();', '__BASE__/a?a=1&b=2'),
        edit(
          'biến đường dẫn',
          "pm.request.url.variables.upsert({ key: 'id', value: '{{x}}' }); pm.request.url.variables.add({ key: 'khac', value: '5' });",
          { method: 'GET', url: url(['u', ':id', ':khac'], [], [{ key: 'id', value: '1' }]) },
        ),
        edit(
          'bật ô đang tắt',
          "pm.request.url.query.each((q) => { q.disabled = !q.disabled; });",
          { method: 'GET', url: url(['a'], [{ key: 'bat', value: '1' }, { key: 'tat', value: '2', disabled: true }]) },
        ),
      ],
    },
  },
  {
    name: 'thêm, đổi, xóa header',
    environment,
    collection: {
      item: [
        edit(
          'headers',
          [
            'const { headers } = pm.request;',
            "headers.add({ key: 'X-Add', value: '{{x}}' }); headers.add('X-Line: tu chuoi'); headers.add({ key: 'X-Off', value: '1', disabled: true });",
            "headers.upsert({ key: 'x-one', value: 'doi' }); headers.upsert({ key: 'X-New', value: 'n' }); headers.remove('X-Two');",
          ],
          { method: 'GET', url: '__BASE__/a', header },
        ),
        edit(
          'hàm của request',
          [
            "pm.request.addHeader({ key: 'X-Add', value: 'a' }); pm.request.addHeader('X-Text: t'); pm.request.upsertHeader({ key: 'X-One', value: 'u' });",
            "pm.request.removeHeader('X-Two'); pm.request.removeHeader('x-three', { ignoreCase: true });",
          ],
          { method: 'GET', url: '__BASE__/a', header },
        ),
        edit('gán value', "pm.request.headers.one('X-Two').value = 'gan'; pm.request.headers.one('X-Three').disabled = true;", { method: 'GET', url: '__BASE__/a', header }),
        edit('clear', 'pm.request.headers.clear();', { method: 'GET', url: '__BASE__/a', header }),
        edit(
          'ghi đè header tự thêm',
          "for (const [key, value] of [['User-Agent', 'rieng'], ['Accept', 'text/plain'], ['Content-Type', 'application/x-thu'], ['Host', 'gia.test']]) pm.request.headers.upsert({ key, value });",
          { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: 'x' } },
        ),
      ],
    },
  },
  {
    name: 'script thêm header trùng tên với header đã gõ nhưng khác chữ hoa chữ thường',
    why: 'Postman bỏ header đã gõ, chỉ gửi header của script; s1post gửi cả hai như khi gõ tay hai header như vậy',
    ours: ({ requests }) => {
      requests[0].headers.splice(0, 2, ['X-One', '1'], ['X-Two', '2']);
      requests[0].headers.splice(3, 0, ['x-one', 'moi']);
    },
    collection: { item: [edit('add', "pm.request.headers.add({ key: 'x-one', value: 'moi' });", { method: 'GET', url: '__BASE__/a', header })] },
  },
  {
    name: 'đổi method, và đổi nhiều phần cùng lúc bằng update',
    environment,
    collection: {
      item: [
        edit('POST thành GET', "pm.request.method = 'GET';", { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: 'x' } }),
        edit('GET thành PUT', "pm.request.method = 'PUT'; pm.request.body = { mode: 'raw', raw: 'x' };", '__BASE__/a'),
        edit('chữ thường', "pm.request.method = 'delete';", '__BASE__/a'),
        edit(
          'update',
          "pm.request.update({ url: '__BASE__/b?z=1', method: 'PATCH', header: [{ key: 'X-Moi', value: '1' }], body: { mode: 'raw', raw: 'moi' } });",
          { method: 'POST', url: '__BASE__/a', header, body: { mode: 'raw', raw: 'cu' } },
        ),
      ],
    },
  },
  {
    name: 'ký HMAC từ method, đường dẫn và body đã thay biến rồi gắn vào header',
    environment: { base: '__BASE__', id: 42, secret: 'bi-mat' },
    collection: {
      item: [
        edit(
          'ký',
          [
            'const body = pm.variables.replaceIn(pm.request.body.raw);',
            'const path = pm.variables.replaceIn(pm.request.url.getPathWithQuery());',
            "const text = [pm.request.method, path, CryptoJS.SHA256(body)].join('\\n');",
            "const signature = CryptoJS.HmacSHA256(text, pm.environment.get('secret')).toString(CryptoJS.enc.Base64);",
            "pm.request.headers.upsert({ key: 'X-Signature', value: signature });",
            "pm.variables.set('body_md5', CryptoJS.MD5(body).toString());",
          ],
          {
            method: 'POST',
            url: '{{base}}/orders/{{id}}?sort=-date&page=2',
            header: [{ key: 'X-Signature', value: 'chua ky' }, { key: 'X-Md5', value: '{{body_md5}}' }],
            body: { mode: 'raw', raw: '{"id": {{id}}, "ten": "Hoa Lê"}', options: { raw: { language: 'json' } } },
          },
        ),
      ],
    },
  },
  {
    name: 'request chạy lại bằng setNextRequest bắt đầu từ bản gốc, không từ bản đã sửa',
    environment: { lan: 0 },
    collection: {
      item: [
        {
          name: 'a',
          event: [
            script(
              'prerequest',
              'console.log(pm.request.url.getPath(), pm.request.headers.count());',
              "pm.request.url.path.push('them'); pm.request.headers.add({ key: 'X-Lan', value: String(pm.environment.get('lan')) });",
            ),
            script('test', "const lan = pm.environment.get('lan') + 1; pm.environment.set('lan', lan); if (lan < 3) pm.execution.setNextRequest('a');"),
          ],
          request: '__BASE__/a',
        },
      ],
    },
  },
];
