// Counts across all scripts of the environment: an old id kept in a global must not clash with a later script's timer.
let next = 1;

const atLeastOne = (delay) => (delay >= 1 ? delay : 1);

// setTimeout and relatives. Rust keeps the clock and calls `fire` when the time comes.
function createTimers(native, report) {
  const timers = new Map();
  let firing = false;

  function start(run, delay, args, repeat) {
    if (typeof run !== 'function') throw new TypeError(`A timer function needs a function, but got ${typeof run}`);
    const id = next;
    next += 1;
    const wait = Math.min(Math.max(Number(delay) || 0, 0), 2 ** 31);
    timers.set(id, { run, args, wait, repeat });
    // Timers that reschedule themselves (setInterval, or setTimeout called inside setTimeout) may run forever.
    native.startTimer(id, wait, repeat || firing);
    return id;
  }

  function stop(id) {
    if (timers.delete(Number(id))) native.stopTimer(Number(id));
  }

  function fire(id) {
    const timer = timers.get(id);
    if (!timer) return;
    if (timer.repeat) native.startTimer(id, timer.wait, true);
    else timers.delete(id);
    firing = true;
    try {
      timer.run(...timer.args);
    } catch (error) {
      report(error);
    } finally {
      firing = false;
    }
  }

  // At least 1 ms as in Node, so setImmediate always runs before setTimeout(run, 0).
  const setTimeout = (run, delay, ...args) => start(run, atLeastOne(delay), args, false);
  // The webapi crate calls this for `AbortSignal.timeout`: the timer does not keep the script running once everything else is done.
  Object.defineProperty(setTimeout, 'unref', { value: native.unrefTimer });

  const api = {
    setTimeout,
    setInterval: (run, delay, ...args) => start(run, atLeastOne(delay), args, true),
    setImmediate: (run, ...args) => start(run, 0, args, false),
    clearTimeout: stop,
    clearInterval: stop,
    clearImmediate: stop,
  };
  return { api, fire };
}

// Timer functions that only learn on each call which script the work belongs to.
function sharedTimers(current, own) {
  const api = {};
  for (const name of ['setTimeout', 'setInterval', 'setImmediate']) api[name] = (...args) => current()?.timers[name](...args);
  for (const name of ['clearTimeout', 'clearInterval', 'clearImmediate']) {
    api[name] = (id) => {
      own?.[name](id);
      current()?.timers[name](id);
    };
  }
  Object.defineProperty(api.setTimeout, 'unref', { value: (id) => current()?.timers.setTimeout.unref(id) });
  return api;
}

module.exports = { createTimers, sharedTimers };
