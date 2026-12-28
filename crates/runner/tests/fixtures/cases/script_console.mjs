// Printed values reach the reader with the right type and full content.
import { script } from '../helpers.mjs';

const one = (name, ...lines) => ({ name, collection: { item: [{ name: 'a', event: [script('test', ...lines)], request: '__BASE__/a' }] } });

export default [
  one('five levels', "for (const level of ['log', 'info', 'warn', 'error', 'debug']) console[level](level, 1);", 'console.log();'),
  one('strings, numbers and primitives', "console.log('ổ\\n', 1.5, 1e21, NaN, -Infinity, 12345678901234567890n, true, null, undefined, Symbol('s'));"),
  one('objects, arrays and holes', "console.log({ a: [1, { b: null }], c: undefined }, [1, , 3], [], {}, Object.create(null));"),
  {
    ...one('Date, RegExp, Map, Set, byte arrays', "console.log(new Date(0), new Date(NaN), /a+/gi, new Map([['k', { v: 1 }]]), new Set([1, 'a']), new Uint8Array([1, 2]), Buffer.from('ab'));"),
    why: 'In Postman an invalid date becomes null and a Buffer a plain byte array. We print what the script passed',
    ours: ({ console }) => {
      console[0][2] = 'Invalid Date';
      console[0][7].type = 'Buffer';
    },
  },
  one('boxed primitives, objects with toJSON', "console.log(new String('s'), new Number(1), new Boolean(false), { toJSON() { return { a: 1 }; } });"),
  one('functions', 'console.log(function named() {}, () => 1, class K {}, { f() {} });'),
  one('custom classes', 'class Point { constructor() { this.x = 1; } get y() { return 2; } }', 'console.log(new Point());'),
  one('errors', "console.log(new TypeError('sai kiểu'), [new Error('trong mảng')]);", "try { null.x; } catch (error) { console.log(error.name); }"),
  one('cyclic objects', 'const a = { b: {} }; a.b.a = a; console.log(a);'),
  one('changing an object after printing', 'const a = { b: 1 }; console.log(a); a.b = 2;'),
];
