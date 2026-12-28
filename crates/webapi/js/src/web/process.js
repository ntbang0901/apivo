// Just enough for the npm libraries. "versions" is empty so a library does not think it runs in
// Node and call fs or net.
module.exports = {
  process: {
    title: 'browser',
    browser: true,
    env: {},
    argv: [],
    version: '',
    versions: {},
    platform: 'browser',
    nextTick(fn, ...args) {
      queueMicrotask(() => fn(...args));
    },
    cwd: () => '/',
    emitWarning() {},
  },
};
