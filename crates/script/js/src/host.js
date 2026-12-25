// Lời gọi ra ngoài (mạng, cookie, vault). Rust trả lời sau, theo số thứ tự.
function createHost(native, state) {
  const waiting = new Map();

  function call(kind, payload) {
    // Script đã xong mà hàm của nó còn được script sau gọi: như Postman, lời gọi không đi đâu và không có trả lời.
    if (state.isOver) return new Promise(() => {});
    return new Promise((resolve, reject) => {
      waiting.set(native.call(kind, JSON.stringify(payload)), { resolve, reject });
    });
  }

  function settle(id, ok, json) {
    const caller = waiting.get(id);
    if (!caller) return;
    waiting.delete(id);
    const value = JSON.parse(json);
    if (ok) caller.resolve(value);
    else caller.reject(toError(value));
  }

  return { call, settle };
}

// Lỗi mạng của Postman liệt kê được cả name lẫn message, nên `JSON.stringify(error)` không ra `{}`.
function toError({ message, code, fields }) {
  if (!code) return new Error(message);
  const Kind = fields?.name === 'RangeError' ? RangeError : Error;
  const error = new Kind(message);
  const shown = { ...fields, code, name: Kind.name, message };
  for (const [key, value] of Object.entries(shown)) {
    Object.defineProperty(error, key, { value, enumerable: true, writable: true, configurable: true });
  }
  return error;
}

// Hàm của Postman nhận callback(lỗi, kết quả), hoặc trả về Promise khi không có callback.
function withCallback(promise, callback) {
  if (typeof callback !== 'function') return promise;
  promise.then(
    (value) => callback(null, value),
    (error) => callback(error),
  );
  return undefined;
}

module.exports = { createHost, toError, withCallback };
