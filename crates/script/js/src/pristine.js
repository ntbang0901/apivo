// Bản gốc của những gì có sẵn. Mọi script của một lần chạy dùng chung một môi trường, nên script trước có thể đã đổi
// chúng, và script sau phải thấy bản đã đổi, giống Postman. Phần khung thì cần bản gốc.
const { defineProperty, getOwnPropertyDescriptor } = Object;
const { ownKeys } = Reflect;

// Chỉ dùng vòng lặp theo số thứ tự: `for...of` và `map` chạy qua chính những hàm có thể đã bị đổi.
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

// Chạy `run` với các hàm gốc, rồi trả lại những gì script đã đổi.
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

// Script đã khóa đối tượng thì đành dùng bản đang có.
function put(target, key, descriptor) {
  try {
    defineProperty(target, key, descriptor);
    return true;
  } catch {
    return false;
  }
}

// Postman đặt lại các biến toàn cục có sẵn ở đầu mỗi script; chỉ biến do script tự tạo mới sống sang script sau.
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
    // Tên các biến do script tạo ra.
    added: () => ownKeys(globalThis).filter((key) => typeof key === 'string' && !known.includes(key)),
  };
}

module.exports = { withOriginals, keepGlobals };
