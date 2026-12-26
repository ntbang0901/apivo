// Các hàm ra chữ của url, query và body, và cách thay biến đường dẫn. Script ký request băm những chuỗi này.
import { script } from '../helpers.mjs';

const show = (code) => `console.log(${code});`;
const one = (name, request, ...lines) => ({ name, collection: { item: [{ name: 'A', event: [script('prerequest', ...lines)], request }] } });
const path = (name, segment, variable) =>
  one(name, { method: 'GET', url: { raw: `__BASE__/${segment}/b`, host: ['__BASE__'], path: [segment, 'b'], variable } }, show('pm.request.url.getPath(), pm.request.url.toString()'));

export default [
  one(
    'dấu &, # và = trong tên, giá trị của query',
    {
      method: 'GET',
      url: { raw: '__BASE__/a', host: ['__BASE__'], path: ['a'], query: [{ key: 'ten', value: 'a&b=c#d' }, { key: 'k=1&2#', value: 'x=y %26' }] },
    },
    show('pm.request.url.toString(), pm.request.url.getQueryString(), pm.request.url.getPathWithQuery()'),
    show('pm.request.url.query.toString(), pm.request.url.query.idx(0).toString(), pm.request.url.query.get("ten")'),
    "const { QueryParam } = require('postman-collection');",
    show("QueryParam.unparse([{ key: '{{a&=#}}', value: '{{b&=#}}&' }, { key: 'x', value: null }])"),
  ),
  one(
    'dấu &, # và = trong body urlencoded',
    { method: 'POST', url: '__BASE__/a', body: { mode: 'urlencoded', urlencoded: [{ key: 'ten', value: 'a&b=c#d' }, { key: 'k=1&2#', value: 'x=y' }] } },
    show('pm.request.body.toString(), pm.request.body.urlencoded.toString()'),
  ),
  path('biến đường dẫn có đuôi', ':id.json', [{ key: 'id', value: '7' }]),
  path('biến đường dẫn đang tắt', ':id', [{ key: 'id', value: '1', disabled: true }]),
  path('biến đường dẫn rỗng', ':id', [{ key: 'id', value: '' }]),
  path('biến đường dẫn trùng tên', ':id', [{ key: 'id', value: '1' }, { key: 'id', value: '2' }]),
  path('biến đường dẫn chưa khai báo', ':id', []),
  {
    name: 'mật khẩu trống trong URL, và chú thích JSON của body không được gửi',
    collection: {
      item: [
        {
          name: 'a',
          event: [
            script('prerequest', "const { protocol, host, port } = new (require('postman-collection').Url)('__BASE__'); pm.request.url = `http://khoa:@${host.join('.')}:${port}/a`;"),
            script('test', 'console.log(pm.request.url.toString(), pm.request.body.raw);'),
          ],
          request: { method: 'GET', url: '__BASE__/a', body: { mode: 'raw', raw: '/* x */ {}', options: { raw: { language: 'json' } } } },
        },
      ],
    },
  },
  {
    name: 'body đang tắt giữ nguyên chú thích JSON',
    collection: {
      item: [
        {
          name: 'a',
          event: [script('test', 'console.log(pm.request.body.raw);')],
          request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '/* x */ {}', disabled: true, options: { raw: { language: 'json' } } } },
        },
      ],
    },
  },
];
