// Giá trị in ra console tới được người đọc với đúng kiểu và đủ nội dung.
import { script } from '../helpers.mjs';

const one = (name, ...lines) => ({ name, collection: { item: [{ name: 'a', event: [script('test', ...lines)], request: '__BASE__/a' }] } });

export default [
  one('object có message và stack không phải là lỗi', "console.log({ message: 'Not found', stack: 'at x', status: 404 });"),
  one('object có khóa __proto__ đọc từ JSON', `console.log(JSON.parse('{"a":1,"__proto__":{"x":1}}'));`),
];
