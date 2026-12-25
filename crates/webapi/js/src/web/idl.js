// Những quy tắc chung của Web IDL mà class JavaScript thường không tự có.

// Prototype của các class ở đây, kèm hàm sao chép cho structuredClone (null nếu chuẩn không cho sao chép).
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

/// undefined khi không phải đối tượng của crate này.
exports.clonerOf = value => {
  for (let p = Object.getPrototypeOf(value); p; p = Object.getPrototypeOf(p)) {
    if (cloners.has(p)) return cloners.get(p);
  }
};

exports.need = (args, count, name) => {
  if (args.length < count) throw new TypeError(name + ' cần ít nhất ' + count + ' tham số, chỉ nhận được ' + args.length);
};

/// Từ điển tùy chọn: bỏ trống và null đều là "không có", còn giá trị nguyên thủy là lỗi.
exports.options = value => {
  if (value == null) return {};
  if (typeof value !== 'object' && typeof value !== 'function') throw new TypeError('Tùy chọn phải là object');
  return value;
};

// Dùng template vì String(Symbol()) không báo lỗi như chuẩn yêu cầu.
const usv = value => `${value}`.toWellFormed();
exports.usv = usv;

exports.isBufferSource = v => ArrayBuffer.isView(v) || v instanceof ArrayBuffer || v instanceof SharedArrayBuffer;

/// Trả về Uint8Array nhìn vào cùng vùng nhớ, không sao chép.
exports.bytes = (value, what = 'Dữ liệu') => {
  if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) return new Uint8Array(value);
  throw new TypeError(what + ' phải là ArrayBuffer, TypedArray hoặc DataView');
};

const IteratorPrototype = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));

/// Thêm entries, keys, values, forEach và Symbol.iterator. list(self) trả về mảng cặp đang sống, nên vòng lặp thấy
/// cả những thay đổi xảy ra trong lúc lặp.
exports.pairs = (C, list) => {
  const state = new WeakMap();
  const proto = Object.create(IteratorPrototype, {
    next: {
      writable: true,
      enumerable: true,
      configurable: true,
      value: function next() {
        const s = state.get(this);
        if (!s) throw new TypeError('Đối tượng không phải ' + C.name + ' Iterator');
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
      if (typeof callback !== 'function') throw new TypeError('forEach cần một hàm');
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
