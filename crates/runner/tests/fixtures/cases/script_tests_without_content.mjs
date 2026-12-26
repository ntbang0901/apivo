// pm.test và pm.expect trên response thật: thứ tự, tên, chỉ số, bất đồng bộ, và câu báo lỗi người dùng đọc được.
import { script } from '../helpers.mjs';

const after = (...lines) => script('test', ...lines);
const one = (name, lines, more = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [after(...lines)], request: '__BASE__/a' }, { name: 'b', event: [after("pm.test('request sau', () => {});")], request: '__BASE__/b' }] },
  replies: { '/a': { headers: [['Content-Type', 'application/json'], ['X-Id', '7']], body: '{"id":7,"name":"Hoa","tags":["a","b"],"nested":{"x":null}}' } },
  ...more,
});
/** Mỗi dòng là một pm.test có tên là chính nó. */
const each = (...codes) => codes.map((code) => `pm.test(${JSON.stringify(code)}, () => { ${code}; });`);

export default [
  one('withoutContent cho response 204', each('pm.response.to.be.withoutContent', 'pm.response.to.have.status(204)'), {
    replies: { '/a': { status: 204, reason: 'No Content' } },
  }),
  one('withoutContent cho response 200', each('pm.response.to.be.withoutContent')),
];
