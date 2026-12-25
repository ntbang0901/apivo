// Vừa đủ cho các thư viện npm. "versions" rỗng để thư viện không tưởng mình đang chạy trong Node rồi gọi fs hay net.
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
