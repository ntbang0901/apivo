// The originals of the built-ins. All scripts of a run share one environment, so an earlier script may have changed
// them, and later scripts must see the changed ones. The framework needs the originals.
const { defineProperty, getOwnPropertyDescriptor } = Object;
const { ownKeys } = Reflect;

// Only index loops: `for...of` and `map` run through the very functions that may have been changed.
function functionsOf(targets) {
  const out = [];
  for (const target of targets) {
    for (const key of ownKeys(target)) {
      const { value } = getOwnPropertyDescriptor(target, key);
      if (typeof value === 'function' && key !== 'constructor') out.push({ target, key, value });
    }
  }
  return out;
}

function prototypeOf(value) {
  return Object.getPrototypeOf(value);
}

const functions = functionsOf([
  Object,
  Array,
  String,
  Number,
  Symbol,
  Promise,
  Date,
  Error,
  Math,
  Reflect,
  globalThis.JSON,
  Object.prototype,
  Function.prototype,
  Array.prototype,
  String.prototype,
  Number.prototype,
  RegExp.prototype,
  Map.prototype,
  Set.prototype,
  WeakMap.prototype,
  Promise.prototype,
  Date.prototype,
  Error.prototype,
  prototypeOf(Uint8Array),
  prototypeOf(Uint8Array.prototype),
  prototypeOf([][Symbol.iterator]()),
  prototypeOf(new Map()[Symbol.iterator]()),
  prototypeOf(new Set()[Symbol.iterator]()),
  prototypeOf(prototypeOf([][Symbol.iterator]())),
]);

// Runs `run` with the original functions, then puts back what the scripts changed.
function withOriginals(run) {
  const changed = [];
  for (let at = 0; at < functions.length; at += 1) {
    const { target, key, value } = functions[at];
    if (target[key] === value) continue;
    const mine = getOwnPropertyDescriptor(target, key);
    if (put(target, key, { value, writable: true, configurable: true })) changed[changed.length] = { target, key, mine };
  }
  try {
    return run();
  } finally {
    for (let at = 0; at < changed.length; at += 1) {
      const { target, key, mine } = changed[at];
      if (mine) put(target, key, mine);
      else delete target[key];
    }
  }
}

// The script froze the object, so the current one has to do.
function put(target, key, descriptor) {
  try {
    defineProperty(target, key, descriptor);
    return true;
  } catch {
    return false;
  }
}

// The built-in globals are reset at the start of every script; only variables the scripts created live on.
function keepGlobals(except) {
  const originals = [];
  const known = ownKeys(globalThis);
  for (const key of known) {
    const descriptor = getOwnPropertyDescriptor(globalThis, key);
    if (descriptor.configurable && !except.includes(key)) originals.push({ key, descriptor });
  }
  return {
    restore() {
      for (let at = 0; at < originals.length; at += 1) {
        const { key, descriptor } = originals[at];
        const now = getOwnPropertyDescriptor(globalThis, key);
        if (now?.value !== descriptor.value || now.get !== descriptor.get) put(globalThis, key, descriptor);
      }
    },
    // The names of variables created by scripts.
    added: () => ownKeys(globalThis).filter((key) => typeof key === 'string' && !known.includes(key)),
  };
}

module.exports = { withOriginals, keepGlobals };
