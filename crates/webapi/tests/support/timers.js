// Minimal timers with a fake clock, so tests do not really wait. In s1post the script runner
// installs these functions.
{
  const queue = [];
  let now = 0, last = 0;
  const add = (fn, ms, args, every) => {
    const t = { id: ++last, at: now + Math.max(1, Number(ms) || 0), fn, args, every, unref() { return t; } };
    queue.push(t);
    return t;
  };
  const clear = t => {
    const i = queue.indexOf(t);
    if (i >= 0) queue.splice(i, 1);
  };
  Object.assign(globalThis, {
    setTimeout: (fn, ms, ...args) => add(fn, ms, args),
    setInterval: (fn, ms, ...args) => add(fn, ms, args, Math.max(1, Number(ms) || 0)),
    setImmediate: (fn, ...args) => Object.assign(add(fn, 0, args), { at: now }),
    clearTimeout: clear,
    clearInterval: clear,
    clearImmediate: clear,
    console: { log() {}, info() {}, warn() {}, error() {}, debug() {} },
    // Returns false when there is nothing left to run.
    __tick() {
      queue.sort((a, b) => a.at - b.at || a.id - b.id);
      const t = queue.shift();
      if (!t) return false;
      now = t.at;
      if (t.every) { t.at += t.every; queue.push(t); }
      t.fn(...t.args);
      return true;
    },
  });
}
