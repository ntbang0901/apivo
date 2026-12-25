// Lời gọi ra ngoài (mạng, cookie, vault). Rust trả lời sau, theo số thứ tự.
function createHost(native) {
  const waiting = new Map();

  function call(kind, payload) {
    return new Promise((resolve, reject) => {
      waiting.set(native.call(kind, JSON.stringify(payload)), { resolve, reject });
    });
  }

  function settle(id, ok, json) {
    const caller = waiting.get(id);
    if (!caller) return;
    waiting.delete(id);
    const value = JSON.parse(json);
    if (ok) {
      caller.resolve(value);
      return;
    }
    const error = new Error(value.message);
    if (value.code) error.code = value.code;
    caller.reject(error);
  }

  return { call, settle };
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

module.exports = { createHost, withCallback };
