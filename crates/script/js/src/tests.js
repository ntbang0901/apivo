const { describe } = require('#errors');

// pm.test. `index` is the call order and `place` the spot in the report, by completion time: a test nested in another
// comes before the one around it. A test still waiting on a Promise or done() takes its spot as soon as its function
// returns, so the order does not change between runs.
// Taken up front: a test must still be recorded after a script changes this function.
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
      // Removed last: out of memory the line above fails, and `failWaiting` still has to see this test to report it.
      waiting.delete(test);
    };
    waiting.add(test);
    const usesCallback = check.length > 0;
    let result;
    let isPromise;
    try {
      result = usesCallback ? check((error) => settle(error !== undefined && error !== null, error)) : check();
      isPromise = result && typeof result === 'object' && 'then' in result && typeof result.then === 'function';
      // Waits for the Promise before reporting, so what follows `await` is checked too.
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

  // The old style: `tests['name'] = condition`, only readable once the script has finished.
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

// Results count for the running script, although `pm` was left by an earlier one in a shared function.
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
