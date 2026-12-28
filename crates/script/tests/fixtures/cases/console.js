//// levels
console.log('a', 'b'); console.info(1); console.warn('w', { a: 1 }); console.error('e'); console.debug('d'); console.log();

//// plain_values
console.log(undefined);
console.log(null);
console.log(true);
console.log(1.5);
console.log(-0);
console.log(NaN);
console.log(Infinity);
console.log(10n);
console.log(Symbol('q'));
console.log('text');

//// containers
console.log({ a: [1, { b: null }], u: undefined }, [1, undefined, [2]], {});
console.log(new Map([['k', { a: 1 }]]), new Set([1, 'a']));

//// circular
const a = { n: 1 }; a.self = a; console.log(a); console.log([a]);
const shared = { s: 1 }; console.log({ x: shared, y: shared });

//// errors
console.log(new Error('e')); console.error(new TypeError('t'), { e: new RangeError('r') });

//// dates_and_patterns
console.log(new Date(0), { d: new Date(5) }, /a/g);

//// functions_and_classes
console.log(function named() {}, () => 1, class K {}, { f() {} });
class Foo { constructor() { this.x = 1; } }
console.log(new Foo());

//// typed_arrays
console.log(new Uint8Array([1, 2]), new ArrayBuffer(2));

//// boxed_and_to_json
console.log(new Boolean(true), new String('s'), { toJSON() { return 'tj'; } }, Object.create({ p: 1 }));

//// postman_objects
console.log(pm.response.headers); console.log(pm.response.headers.idx(0));

//// promise
//: why: "The reference prints {}; naming the Promise helps people notice a missing await"
//: ours: {"console":[["log","[Promise]"]]}
console.log(Promise.resolve(1));

//// long_nesting
console.log([[[[[[1]]]]]]);
