const { describe } = require('#errors');

// pm.test. Số thứ tự được cấp lúc gọi, nên kết quả xếp theo thứ tự trong script dù xong sớm hay muộn.
function createTests(native, chainTo) {
  const waiting = new Map();
  let next = 0;

  function finish(index, name, status, error) {
    const parts = error ? [error.name, error.message, error.stack] : [];
    native.test(index, name.toWellFormed(), status, parts.map((part) => part.toWellFormed()));
  }

  function run(name, check) {
    const index = next;
    next += 1;
    if (typeof check !== 'function') {
      finish(index, name, 'passed');
      return;
    }
    let open = true;
    const settle = (failed, error) => {
      if (!open) return;
      open = false;
      waiting.delete(index);
      finish(index, name, failed ? 'failed' : 'passed', failed ? describe(error) : undefined);
    };
    waiting.set(index, name);
    const usesCallback = check.length > 0;
    try {
      const result = usesCallback ? check((error) => settle(error !== undefined && error !== null, error)) : check();
      // Khác Postman: chờ Promise xong mới báo, để phần sau `await` cũng được kiểm tra.
      if (result && typeof result === 'object' && 'then' in result && typeof result.then === 'function') {
        result.then(
          () => usesCallback || settle(false),
          (error) => settle(true, error),
        );
      } else if (!usesCallback) settle(false);
    } catch (error) {
      settle(true, error);
    }
  }

  const test = (name, check) => {
    run(String(name), check);
    return chainTo();
  };
  test.skip = (name) => {
    finish(next, String(name), 'skipped');
    next += 1;
    return chainTo();
  };
  test.index = () => next;

  // Kiểu cũ: `tests['tên'] = điều kiện`, chỉ đọc được khi script đã chạy xong.
  function reportLegacy(tests) {
    for (const [name, value] of Object.entries(tests)) {
      const error = value ? undefined : describe(legacyFailure(value));
      finish(next, name, value ? 'passed' : 'failed', error);
      next += 1;
    }
  }

  function failWaiting(error) {
    for (const [index, name] of waiting) finish(index, name, 'failed', describe(error));
    waiting.clear();
  }

  return { test, reportLegacy, failWaiting, isWaiting: () => waiting.size > 0 };
}

function legacyFailure(value) {
  const { AssertionError } = require('#expect').chai();
  return new AssertionError(`expected ${String(value)} to be truthy`);
}

module.exports = { createTests };
