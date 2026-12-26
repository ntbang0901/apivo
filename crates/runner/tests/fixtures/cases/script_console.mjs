// Giá trị in ra console tới được người đọc với đúng kiểu và đủ nội dung.
import { script } from '../helpers.mjs';

const one = (name, ...lines) => ({ name, collection: { item: [{ name: 'a', event: [script('test', ...lines)], request: '__BASE__/a' }] } });

export default [
  one('năm mức', "for (const level of ['log', 'info', 'warn', 'error', 'debug']) console[level](level, 1);", 'console.log();'),
  one('chữ, số và các giá trị đơn', "console.log('ổ\\n', 1.5, 1e21, NaN, -Infinity, 12345678901234567890n, true, null, undefined, Symbol('s'));"),
  one('object, mảng và chỗ trống', "console.log({ a: [1, { b: null }], c: undefined }, [1, , 3], [], {}, Object.create(null));"),
  {
    ...one('Date, RegExp, Map, Set, mảng byte', "console.log(new Date(0), new Date(NaN), /a+/gi, new Map([['k', { v: 1 }]]), new Set([1, 'a']), new Uint8Array([1, 2]), Buffer.from('ab'));"),
    why: 'Ngày không hợp lệ ở Postman thành null, Buffer thành mảng byte thường. Ta in đúng thứ mà script đã đưa vào',
    ours: ({ console }) => {
      console[0][2] = 'Invalid Date';
      console[0][7].type = 'Buffer';
    },
  },
  one('object bọc giá trị đơn, object có toJSON', "console.log(new String('s'), new Number(1), new Boolean(false), { toJSON() { return { a: 1 }; } });"),
  one('hàm', 'console.log(function named() {}, () => 1, class K {}, { f() {} });'),
  one('class riêng', 'class Point { constructor() { this.x = 1; } get y() { return 2; } }', 'console.log(new Point());'),
  one('lỗi', "console.log(new TypeError('sai kiểu'), [new Error('trong mảng')]);", "try { null.x; } catch (error) { console.log(error.name); }"),
  one('object trỏ vòng', 'const a = { b: {} }; a.b.a = a; console.log(a);'),
  one('sửa object sau khi in', 'const a = { b: 1 }; console.log(a); a.b = 2;'),
];
