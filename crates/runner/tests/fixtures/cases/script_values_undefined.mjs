// Giá trị đủ kiểu đặt vào biến rồi đọc ra ở script, ở {{biến}} và ở request sau.
import { script } from '../helpers.mjs';

// Mỗi ca một request, script chạy sau khi có response, trừ khi ghi rõ là trước.
const one = (name, exec, { reply, before, next, ...rest } = {}) => ({
  name,
  ...rest,
  ...(reply && { replies: { '/a': reply } }),
  collection: {
    ...(rest.variable && { variable: rest.variable }),
    item: [
      { name: 'A', event: [...(before ? [script('prerequest', ...[before].flat())] : []), ...(exec ? [script('test', ...[exec].flat())] : [])], request: '__BASE__/a' },
      ...(next ? [{ name: 'B', request: { method: 'POST', url: '__BASE__/b', body: { mode: 'raw', raw: next } } }] : []),
    ],
  },
});

export default [
  one('đặt undefined rồi dùng ở request sau', "pm.environment.set('x', undefined); console.log(pm.environment.get('x'), pm.environment.has('x'), pm.variables.replaceIn('[{{x}}]'), typeof pm.environment.toObject().x);", { next: '[{{x}}]' }),
];
