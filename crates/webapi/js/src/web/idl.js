// The common Web IDL rules that JavaScript classes do not get on their own.

// Prototypes of the classes here, with their structuredClone copy function (null when the standard
// forbids cloning).
const cloners = new WeakMap();

exports.define = (C, clone = null) => {
  for (const target of [C.prototype, C]) {
    for (const key of Object.getOwnPropertyNames(target)) {
      if (['constructor', 'prototype', 'name', 'length'].includes(key) || key.startsWith('_')) continue;
      const d = Object.getOwnPropertyDescriptor(target, key);
      if (d.configurable) Object.defineProperty(target, key, { ...d, enumerable: true });
    }
  }
  Object.defineProperty(C.prototype, Symbol.toStringTag, { value: C.name, configurable: true });
  cloners.set(C.prototype, clone);
};

/// undefined when this is not an object of this crate.
exports.clonerOf = value => {
  for (let p = Object.getPrototypeOf(value); p; p = Object.getPrototypeOf(p)) {
    if (cloners.has(p)) return cloners.get(p);
  }
};

exports.need = (args, count, name) => {
  if (args.length < count) throw new TypeError(name + ' needs at least ' + count + ' arguments, got ' + args.length);
};

/// An options dictionary: missing and null both mean "none", while a primitive is an error.
exports.options = value => {
  if (value == null) return {};
  if (typeof value !== 'object' && typeof value !== 'function') throw new TypeError('Options must be an object');
  return value;
};

// A template is used because String(Symbol()) does not throw as the standard requires.
const usv = value => `${value}`.toWellFormed();
exports.usv = usv;

exports.isBufferSource = v => ArrayBuffer.isView(v) || v instanceof ArrayBuffer || v instanceof SharedArrayBuffer;

/// Returns a Uint8Array over the same memory, without copying.
exports.bytes = (value, what = 'The data') => {
  if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) return new Uint8Array(value);
  throw new TypeError(what + ' must be an ArrayBuffer, TypedArray or DataView');
};

const IteratorPrototype = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));

/// Adds entries, keys, values, forEach and Symbol.iterator. list(self) returns the live array of
/// pairs, so a loop also sees changes made while iterating.
exports.pairs = (C, list) => {
  const state = new WeakMap();
  const proto = Object.create(IteratorPrototype, {
    next: {
      writable: true,
      enumerable: true,
      configurable: true,
      value: function next() {
        const s = state.get(this);
        if (!s) throw new TypeError('The object is not a ' + C.name + ' Iterator');
        const pair = list(s.target)[s.index];
        if (!pair) return { value: undefined, done: true };
        s.index++;
        return { value: s.pick(pair), done: false };
      },
    },
    [Symbol.toStringTag]: { value: C.name + ' Iterator', configurable: true },
  });
  const iterate = (target, pick) => {
    list(target);
    const it = Object.create(proto);
    state.set(it, { target, pick, index: 0 });
    return it;
  };
  const methods = {
    entries() { return iterate(this, ([k, v]) => [k, v]); },
    keys() { return iterate(this, pair => pair[0]); },
    values() { return iterate(this, pair => pair[1]); },
    forEach(callback, thisArg = undefined) {
      exports.need(arguments, 1, 'forEach');
      if (typeof callback !== 'function') throw new TypeError('forEach needs a function');
      for (let i = 0; i < list(this).length; i++) {
        const [k, v] = list(this)[i];
        callback.call(thisArg, v, k, this);
      }
    },
  };
  for (const [name, value] of Object.entries(methods)) {
    Object.defineProperty(C.prototype, name, { value, writable: true, enumerable: true, configurable: true });
  }
  Object.defineProperty(C.prototype, Symbol.iterator, { value: methods.entries, writable: true, configurable: true });
};
