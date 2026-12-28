// A read-only, non-enumerable property. Assigning to it is ignored instead of breaking `pm`.
function constant(target, key, value) {
  Object.defineProperty(target, key, { value, configurable: true });
}

// Computes the value on first read and keeps it.
function lazy(target, key, make) {
  let value;
  let ready = false;
  Object.defineProperty(target, key, {
    configurable: true,
    get() {
      if (!ready) {
        value = make();
        ready = true;
      }
      return value;
    },
  });
}

// Like `lazy` but assignable: old-style globals are often overwritten by scripts.
function lazyGlobal(target, key, make) {
  const keep = (value) => Object.defineProperty(target, key, { value, writable: true, configurable: true });
  Object.defineProperty(target, key, {
    configurable: true,
    get() {
      const value = make();
      keep(value);
      return value;
    },
    set: keep,
  });
}

module.exports = { constant, lazy, lazyGlobal };
