// One script: its own `pm` and variables, and the functions Rust uses to drive the event loop.
const errors = require('#errors');
const { lazyGlobal } = require('#define');
const { createConsole } = require('#console');
const { createHost } = require('#host');
const { createPm, createScopes } = require('#pm');
const { createTests } = require('#tests');
const { createTimers, sharedTimers } = require('#timers');
const outcome = require('#outcome');

// Runs in the middle of user code, when built-ins may have been changed by an earlier script.
const { apply } = Reflect;
const { then } = Promise.prototype;

function createScript({ native, input, modules, current, isMemoryFull }) {
  const state = { done: false, isOver: false, error: undefined, next: undefined, visualizer: undefined, legacyTests: undefined };
  // Functions a script leaves for later ones still hold this `console`. Then it prints for the running script.
  const console = createConsole(current);

  // The outcome holds only one error. Later errors still have to be visible, so they go to the console.
  const keep = (error) => {
    const described = errors.describe(error);
    if (state.error) console.error(described.stack);
    else state.error = described;
  };
  // With memory completely gone even reporting fails; `finish` has extra memory and will report.
  const report = (error) => {
    try {
      keep(error);
    } catch (problem) {
      if (!isMemoryFull()) throw problem;
    }
  };

  errors.addSource(input.script);
  const timers = createTimers(native, report);
  const host = createHost(native);
  const script = { native, host, timers: timers.api, isOver: () => state.isOver };
  // A function a script left behind (such as `sleep`) works for the script calling it. So does one waiting on `runRequest`:
  // while waiting, its own timers and answers are not processed.
  const worker = () => {
    const found = current();
    return found?.isOver() ? undefined : found;
  };
  const call = (kind, payload) => {
    const found = worker();
    // A `runRequest` holding the variables of a finished `pm` cannot be passed on: it goes nowhere and gets no answer.
    if (!found || (kind === 'run' && state.isOver)) return new Promise(() => {});
    return found.host.call(kind, payload);
  };
  const scopes = createScopes(input, native);
  const tests = createTests(native);
  const pm = createPm({ input, native, host: { call }, current, scopes, state });

  // These names are not on globalThis; the wrapper code brings them into the script's sight, so each script has its own.
  const scope = Object.create(null);
  const define = (key, value) => Object.defineProperty(scope, key, { value, writable: true, configurable: true });
  define('pm', pm);
  define('console', console);
  for (const [name, run] of Object.entries(sharedTimers(worker, timers.api))) define(name, run);
  if (!/^\s*(['"])use sandbox2\1/.test(input.script.source)) {
    require('#legacy').install({ input, pm, modules, state, lazyGlobal: (key, make) => lazyGlobal(scope, key, make) });
  }

  // `this` at the top level: sees everything, but assigning to it does not create a global.
  const self = Object.create(globalThis, Object.getOwnPropertyDescriptors(scope));

  const rejected = new Map();
  const failures = [];
  const hooks = {
    run(wrapper) {
      const finished = () => {
        state.done = true;
      };
      const failed = (error) => {
        state.done = true;
        report(error);
      };
      apply(then, apply(wrapper(scope), self, []), [finished, failed]);
    },
    fire: timers.fire,
    // Whether anything of the script is still waiting, timers aside.
    isUnfinished: () => !state.done || tests.isWaiting(),
    settle: host.settle,
    report,
    // The script does not compile.
    fail(error, hasExtraBrace) {
      state.done = true;
      report(hasExtraBrace ? new SyntaxError("Unexpected token '}'") : error);
    },
    // Used when reporting the error itself fails.
    remember(error) {
      if (!isMemoryFull()) failures.push(error);
    },
    // Called when jobs run out: a Promise still unhandled by now is the script's error.
    reportRejections() {
      if (!rejected.size) return;
      const reasons = [...rejected.values()];
      rejected.clear();
      reasons.forEach(report);
    },
    // `stopped` is why it was stopped midway, empty when the script finished by itself. `stack` is where it was running then.
    finish(stopped, skipped, stack) {
      if (isMemoryFull()) state.error = errors.OUT_OF_MEMORY;
      failures.forEach(report);
      if (stopped) report(errors.make('TimeoutError', stopped, stack));
      if (!skipped) {
        // Out of memory, the running test cannot record its result although it failed.
        const cause = state.error?.name === 'InternalError' ? state.error : undefined;
        const message = cause?.message ?? (stopped || 'the test never finished: done() was not called, or a Promise never settled');
        tests.failWaiting(errors.make(cause?.name ?? 'TimeoutError', message));
        if (state.legacyTests) tests.reportLegacy(state.legacyTests);
        if (!stopped && !state.done && !state.error) report(new Error('the script is waiting for a Promise that never settles'));
      }
      const result = JSON.stringify({
        scopes: outcome.changedScopes(scopes),
        request: outcome.changedRequest(state, input.request),
        next: state.next,
        visualizer: state.visualizer,
        error: state.error,
      });
      state.isOver = true;
      return result;
    },
  };

  return Object.assign(script, {
    hooks,
    tests,
    onRejection(promise, reason, isHandled) {
      if (isHandled) rejected.delete(promise);
      else rejected.set(promise, reason);
    },
  });
}

module.exports = { createScript };
