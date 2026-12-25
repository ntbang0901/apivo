// pm.test và pm.expect trên response thật: thứ tự, tên, chỉ số, bất đồng bộ, và câu báo lỗi người dùng đọc được.
import { script } from '../helpers.mjs';

const after = (...lines) => script('test', ...lines);
const one = (name, lines, more = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [after(...lines)], request: '__BASE__/a' }, { name: 'b', event: [after("pm.test('request sau', () => {});")], request: '__BASE__/b' }] },
  replies: { '/a': { headers: [['Content-Type', 'application/json'], ['X-Id', '7']], body: '{"id":7,"name":"Hoa","tags":["a","b"],"nested":{"x":null}}' } },
  ...more,
});

export default [
  one('câu lỗi nêu đúng tên hàm khi trên dòng có chữ tiếng Việt', [
    "pm.test('khong dau', () => { const list = pm.response.json(); list.khongCo(); });",
    "pm.test('đọc được danh sách', () => { const list = pm.response.json(); list.khongCo(); });",
  ]),
];
