// pm.test and pm.expect on real responses: order, names, indexes, async, and the failure messages users read.
import { script } from '../helpers.mjs';

const after = (...lines) => script('test', ...lines);
const one = (name, lines, more = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [after(...lines)], request: '__BASE__/a' }, { name: 'b', event: [after("pm.test('request sau', () => {});")], request: '__BASE__/b' }] },
  replies: { '/a': { headers: [['Content-Type', 'application/json'], ['X-Id', '7']], body: '{"id":7,"name":"Hoa","tags":["a","b"],"nested":{"x":null}}' } },
  ...more,
});

export default [
  one('the error names the right function when the line holds Vietnamese text', [
    "pm.test('khong dau', () => { const list = pm.response.json(); list.khongCo(); });",
    "pm.test('đọc được danh sách', () => { const list = pm.response.json(); list.khongCo(); });",
  ]),
];
