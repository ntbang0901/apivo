// Thuộc tính chỉ đọc, không liệt kê được. Gán đè bị bỏ qua thay vì làm hỏng `pm`.
function constant(target, key, value) {
  Object.defineProperty(target, key, { value, configurable: true });
}

// Tính giá trị ở lần đọc đầu tiên rồi giữ lại.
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

// Thư viện hay đọc biến toàn cục cùng tên với nó (lodash đọc `_`). Không chặn thì nó tự tải lại chính mình mãi.
let loading = 0;
function whileLoading(run) {
  loading += 1;
  try {
    return run();
  } finally {
    loading -= 1;
  }
}

// Như `lazy` nhưng gán được: biến toàn cục kiểu cũ hay bị script ghi đè.
function lazyGlobal(key, make) {
  const keep = (value) => Object.defineProperty(globalThis, key, { value, writable: true, configurable: true });
  Object.defineProperty(globalThis, key, {
    configurable: true,
    get() {
      if (loading) return undefined;
      const value = make();
      keep(value);
      return value;
    },
    set: keep,
  });
}

module.exports = { constant, lazy, lazyGlobal, whileLoading };
