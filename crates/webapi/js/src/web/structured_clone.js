const { need, clonerOf } = require('web/idl');

const refuse = what => {
  throw new DOMException(what + ' cannot be cloned', 'DataCloneError');
};

// Ask for the real type of an object with a function that only works on that type: a script can
// fake Symbol.toStringTag.
const brand = check => value => {
  try {
    check(value);
    return true;
  } catch {
    return false;
  }
};
const getter = (C, name) => {
  const { get } = Object.getOwnPropertyDescriptor(C.prototype, name);
  return brand(v => get.call(v));
};
const method = (C, name, ...args) => {
  const fn = C.prototype[name];
  return brand(v => fn.call(v, ...args));
};
const isMap = getter(Map, 'size');
const isSet = getter(Set, 'size');
const isDate = method(Date, 'getTime');
const isArrayBuffer = getter(ArrayBuffer, 'byteLength');
const isSharedBuffer = getter(SharedArrayBuffer, 'byteLength');
const boxes = [Boolean, Number, String, BigInt].map(C => [C, method(C, 'valueOf')]);
const uncloneable = [
  ['WeakMap', method(WeakMap, 'has', {})],
  ['WeakSet', method(WeakSet, 'has', {})],
  ['WeakRef', method(WeakRef, 'deref')],
  ['Promise', v => v instanceof Promise],
  ['Iterator', v => v instanceof Iterator || /Generator/.test(Object.prototype.toString.call(v))],
];
const errors = { Error, EvalError, RangeError, ReferenceError, SyntaxError, TypeError, URIError };

const cloneError = (value, walk, seen) => {
  const C = Object.hasOwn(errors, value.name) ? errors[value.name] : Error;
  const copy = new C();
  seen.set(value, copy);
  for (const key of ['message', 'stack', 'cause']) {
    const d = Object.getOwnPropertyDescriptor(value, key);
    if (!d || !('value' in d)) continue;
    const v = key === 'cause' ? walk(d.value) : `${d.value}`;
    Object.defineProperty(copy, key, { value: v, writable: true, enumerable: false, configurable: true });
  }
  return copy;
};

const cloneBuffer = value => {
  if (!value.resizable) return value.slice(0);
  const copy = new ArrayBuffer(value.byteLength, { maxByteLength: value.maxByteLength });
  new Uint8Array(copy).set(new Uint8Array(value));
  return copy;
};

const cloneView = (value, walk) => {
  const buffer = walk(value.buffer);
  if (value instanceof DataView) return new DataView(buffer, value.byteOffset, value.byteLength);
  const tag = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Uint8Array.prototype), Symbol.toStringTag).get.call(value);
  return new globalThis[tag](buffer, value.byteOffset, value.length);
};

const clone = (root, transferred) => {
  const seen = new Map(transferred);

  const copyProperties = (from, to) => {
    for (const key of Object.keys(from)) {
      if (Object.hasOwn(from, key)) {
        Object.defineProperty(to, key, { value: walk(from[key]), writable: true, enumerable: true, configurable: true });
      }
    }
    return to;
  };

  const walk = value => {
    if (typeof value === 'symbol') refuse('Symbol');
    if (typeof value === 'function') refuse('A function');
    if (typeof value !== 'object' || value === null) return value;
    if (seen.has(value)) return seen.get(value);
    const keep = copy => {
      seen.set(value, copy);
      return copy;
    };

    if (Array.isArray(value)) return copyProperties(value, keep(new Array(value.length)));
    const proto = Object.getPrototypeOf(value);
    // Shortcut for most cases: a plain object cannot be any special type below, unless its
    // prototype was changed.
    if (proto !== Object.prototype && proto !== null) {
      const cloner = clonerOf(value);
      if (cloner) return keep(cloner(value));
      if (cloner === null) refuse(value.constructor?.name ?? 'An object');
    }
    if (ArrayBuffer.isView(value)) return keep(cloneView(value, walk));
    if (value instanceof DOMException) return keep(new DOMException(value.message, value.name));
    if (Error.isError(value)) return cloneError(value, walk, seen);
    if (proto !== Object.prototype && proto !== null) {
      if (isArrayBuffer(value)) return keep(cloneBuffer(value));
      if (isSharedBuffer(value)) return keep(value);
      if (isDate(value)) return keep(new Date(Date.prototype.getTime.call(value)));
      if (value instanceof RegExp) return keep(new RegExp(value.source, value.flags));
      if (isMap(value)) {
        const copy = keep(new Map());
        for (const [k, v] of [...Map.prototype.entries.call(value)]) copy.set(walk(k), walk(v));
        return copy;
      }
      if (isSet(value)) {
        const copy = keep(new Set());
        for (const v of [...Set.prototype.values.call(value)]) copy.add(walk(v));
        return copy;
      }
      for (const [C, is] of boxes) if (is(value)) return keep(Object(C.prototype.valueOf.call(value)));
      for (const [name, is] of uncloneable) if (is(value)) refuse(name);
    }
    return copyProperties(value, keep({}));
  };

  return walk(root);
};

function structuredClone(value, options = undefined) {
  need(arguments, 1, 'structuredClone');
  const list = options?.transfer === undefined ? [] : [...options.transfer];
  const moved = new Map();
  for (const item of list) {
    if (item === null || typeof item !== 'object' || !isArrayBuffer(item)) refuse('A value in transfer');
    if (item.detached) refuse('A detached ArrayBuffer');
    if (moved.has(item)) refuse('A repeated ArrayBuffer in transfer');
    moved.set(item, null);
  }
  if (!list.length) return clone(value, moved);
  // Clone first, detach memory after: if cloning fails the original data is still intact.
  const placeholders = list.map(item => [item, cloneBuffer(item)]);
  const copy = clone(value, new Map(placeholders));
  for (const item of list) item.transfer();
  return copy;
}

module.exports = { structuredClone };
