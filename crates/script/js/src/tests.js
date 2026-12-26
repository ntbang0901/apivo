const { describe } = require('#errors');

// pm.test. `index` là thứ tự gọi, còn `place` là chỗ đứng trong báo cáo, theo lúc xong như Postman: test nằm trong
// test khác đứng trước test bao nó. Test còn chờ Promise hay done() thì giữ chỗ ngay khi hàm của nó trả về, để thứ tự
// không đổi giữa các lần chạy.
// Lấy sẵn: script đổi hàm này rồi thì test vẫn phải được ghi lại.
const { apply } = Reflect;
const { toWellFormed } = String.prototype;
const clean = (text) => apply(toWellFormed, text, []);

function createTests(native) {
  const waiting = new Set();
  let called = 0;
  let placed = 0;
  const count = () => {
    called += 1;
    return called - 1;
  };
  const take = () => {
    placed += 1;
    return placed;
  };

  function finish({ index, place = take(), name }, status, error) {
    const parts = error ? [clean(error.name), clean(error.message), clean(error.stack)] : [];
    native.test(place, index, clean(name), status, parts);
  }

  function run(name, check) {
    const test = { name, index: count(), place: undefined };
    if (typeof check !== 'function') {
      finish(test, 'passed');
      return;
    }
    let open = true;
    const settle = (failed, error) => {
      if (!open) return;
      open = false;
      const described = failed ? describe(error) : undefined;
      finish(test, failed ? 'failed' : 'passed', described);
      // Bỏ sau cùng: hết bộ nhớ thì dòng trên hỏng, và `failWaiting` phải còn thấy test này để báo.
      waiting.delete(test);
    };
    waiting.add(test);
    const usesCallback = check.length > 0;
    let result;
    let isPromise;
    try {
      result = usesCallback ? check((error) => settle(error !== undefined && error !== null, error)) : check();
      isPromise = result && typeof result === 'object' && 'then' in result && typeof result.then === 'function';
      // Khác Postman: chờ Promise xong mới báo, để phần sau `await` cũng được kiểm tra.
      if (isPromise) {
        result.then(
          () => usesCallback || settle(false),
          (error) => settle(true, error),
        );
      }
    } catch (error) {
      settle(true, error);
      return;
    }
    if (!isPromise && !usesCallback) settle(false);
    else if (waiting.has(test)) test.place = take();
  }

  // Kiểu cũ: `tests['tên'] = điều kiện`, chỉ đọc được khi script đã chạy xong.
  function reportLegacy(tests) {
    for (const [name, value] of Object.entries(tests)) {
      const error = value ? undefined : describe(legacyFailure(value));
      finish({ name, index: count() }, value ? 'passed' : 'failed', error);
    }
  }

  function failWaiting(error) {
    for (const test of waiting) finish(test, 'failed', describe(error));
    waiting.clear();
  }

  return {
    run,
    skip: (name) => finish({ name, index: count() }, 'skipped'),
    count: () => called,
    reportLegacy,
    failWaiting,
    isWaiting: () => waiting.size > 0,
  };
}

// Kết quả tính cho script đang chạy, dù `pm` là của script trước để lại trong một hàm dùng chung.
function createTestFunction(current, chainTo) {
  const test = (name, check) => {
    current()?.tests.run(String(name), check);
    return chainTo();
  };
  test.skip = (name) => {
    current()?.tests.skip(String(name));
    return chainTo();
  };
  test.index = () => current()?.tests.count();
  return test;
}

function legacyFailure(value) {
  const { AssertionError } = require('#expect').chai();
  return new AssertionError(`expected ${String(value)} to be truthy`);
}

module.exports = { createTests, createTestFunction };
