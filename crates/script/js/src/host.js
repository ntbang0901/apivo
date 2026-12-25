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

function toError({ message, code }) {
  const error = new Error(message);
  if (code) error.code = code;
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
