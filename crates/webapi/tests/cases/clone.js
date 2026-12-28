//# clone primitives
return [1, 'a', true, null, undefined, 10n, NaN, -0].map(x => structuredClone(x));
//# clone nested data is deep
const a = { x: [1, { y: 2 }], z: undefined }; const b = structuredClone(a); b.x[1].y = 3; return [a, b, Object.keys(b)];
//# clone cycles and shared references
const a = { n: 1 }; a.self = a; a.p = a.q = { r: 1 }; const b = structuredClone(a); return [b.self === b, b !== a, b.p === b.q, b.p !== a.p];
//# clone Map and Set
const k = {}; const m = structuredClone(new Map([[k, k], ['s', new Set([1, 'x'])]])); const [[k2, v2]] = m; return [m, k2 === v2, k2 !== k];
//# clone Date and RegExp
const r = /a(b)/gi; r.lastIndex = 3; const [d, s] = structuredClone([new Date(86400000), r]); return [d, d instanceof Date, String(s), s.flags, s.lastIndex];
//# clone boxed primitives
return structuredClone([new Number(5), new String('q'), new Boolean(false), Object(3n)]).map(x => [typeof x, Object.prototype.toString.call(x), String(x)]);
//# clone ArrayBuffer and views share one buffer
const buf = unhex('01020304').buffer; const c = structuredClone({ buf, a: new Uint8Array(buf, 1, 2), b: new Uint16Array(buf), d: new DataView(buf, 2) }); return [hex(c.buf), hex(c.a), c.a.buffer === c.buf, c.b.buffer === c.buf, c.buf !== buf, c.a.byteOffset, c.d.byteOffset, c.d.byteLength, c.d instanceof DataView];
//# clone every typed array
return structuredClone([new Int8Array([-1]), new Uint8ClampedArray([300]), new Int16Array([5]), new Uint32Array([7]), new Float32Array([1.5]), new Float64Array([2.5]), new BigInt64Array([-9n])]).map(x => [x.constructor.name, String(x)]);
//# clone errors
const e = new RangeError('m', { cause: { c: 1 } }); e.extra = 5; const c = structuredClone(e); const o = new Error('q'); o.name = 'Custom'; const d = structuredClone(o); return [c instanceof RangeError, c.name, c.message, c.cause, c.extra, d.name, Object.getPrototypeOf(d) === Error.prototype, typeof c.stack];
//# clone sparse arrays and extra properties
const a = [1, , 3]; a.k = 'v'; const b = structuredClone(a); return [b.length, 1 in b, b.k, Array.isArray(b)];
//# clone drops prototype, accessors and symbols
class A { constructor() { this.x = 1; } get y() { return 2; } } const o = new A(); o[Symbol('s')] = 1; Object.defineProperty(o, 'hid', { value: 1 }); Object.defineProperty(o, 'g', { get: () => 7, enumerable: true }); const c = structuredClone(o); return [c, c.constructor === Object, Object.getOwnPropertyDescriptor(c, 'g')];
//# clone rejects functions and symbols
return [await fail(() => structuredClone(() => 1)), await fail(() => structuredClone({ a: Symbol('q') })), await fail(() => structuredClone(Symbol.iterator)), await fail(() => structuredClone([function f() {}]))];
//# clone rejects objects without a serialized form
//! EventTarget and AbortSignal have no serialized form in the standard; Node quietly returns an empty object.
//= ["DOMException DataCloneError 25", "DOMException DataCloneError 25", "DOMException DataCloneError 25", "DOMException DataCloneError 25", "DOMException DataCloneError 25", "DOMException DataCloneError 25", "DOMException DataCloneError 25"]
return Promise.all([new WeakMap(), new WeakSet(), Promise.resolve(), new WeakRef({}), (function* () {})(), new EventTarget(), new AbortController().signal].map(x => fail(() => structuredClone(x))));
//# clone transfer detaches the source
const u = unhex('0102'); const c = structuredClone({ u }, { transfer: [u.buffer] }); return [hex(c.u), u.byteLength, u.buffer.byteLength];
//# clone transfer errors
const u = unhex('01'); return [await fail(() => structuredClone(1, { transfer: [{}] })), await fail(() => structuredClone(1, { transfer: [u.buffer, u.buffer] })), await fail(() => structuredClone())];
//# clone Blob and File
const [b, f] = structuredClone([new Blob(['ab'], { type: 't/x' }), new File(['c'], 'n.txt', { lastModified: 5 })]); return [await b.text(), b.type, f.name, f.lastModified, await f.text(), f instanceof File];
//# clone Error in a cycle through cause
const e = new Error('a'); e.cause = e; const c = structuredClone(e); return c.cause === c;
//# clone key order
return Object.keys(structuredClone({ b: 1, 2: 1, a: 1, 1: 1 }));
//# structuredClone keeps a property named __proto__
const c = structuredClone(JSON.parse('{"__proto__": {"x": 1}, "a": 2}')); return [Object.keys(c), c.x, Object.getPrototypeOf(c) === Object.prototype];
