// Từng phần của pm.request.url trong script test: URL thiếu đường dẫn, có #, có tham số tắt và biến đường dẫn.
import { script } from '../helpers.mjs';

const { exec } = script(
  'test',
  'const { url } = pm.request;',
  'console.log(url.toString(), url.getPath(), url.getQueryString(), url.hash, url.query.count(), url.variables.count());',
  'console.log(url.toJSON());',
).script;
const see = (name, url) => ({
  name,
  environment: { x: 'á b' },
  collection: { item: [{ name: 'A', event: [script('test', ...exec)], request: { method: 'GET', url } }] },
});

export default [
  see('không có đường dẫn', '__BASE__'),
  see('chữ có dấu ở đường dẫn, query và sau dấu #', '__BASE__/ổ?q=a b&t=%20&r=x+y#c d'),
  see('biến đường dẫn và tham số đang tắt', {
    raw: '__BASE__/:id/:8080?x={{x}}&tat=1',
    host: ['__BASE__'],
    path: [':id', ':8080'],
    query: [{ key: 'x', value: '{{x}}' }, { key: 'tat', value: '1', disabled: true }, { key: 'rong', value: '' }, { key: 'khong', value: null }],
    variable: [{ key: 'id', value: '{{x}}' }],
  }),
  see('địa chỉ gõ chữ hoa và không nối được', 'HTTP://LocalHost:1/A?B'),
];
