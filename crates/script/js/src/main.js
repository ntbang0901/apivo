// Điểm vào. Rust gọi hàm này một lần cho mỗi script và nhận lại các hàm để lái vòng lặp sự kiện.
const json = require('#json');
const errors = require('#errors');
const expect = require('#expect');
const { createConsole } = require('#console');
const { createHost } = require('#host');
const { createModules } = require('#modules');
const { createPm, createScopes } = require('#pm');
const { createTests } = require('#tests');
const { createTimers } = require('#timers');
const outcome = require('#outcome');

module.exports = function start(native, inputJson, registryName) {
  const input = JSON.parse(inputJson);
  const state = { done: false, error: undefined, next: undefined, visualizer: undefined, legacyTests: undefined };
  const console = createConsole(native);

  // Outcome chỉ chứa một lỗi. Lỗi sau đó vẫn phải thấy được nên in ra console.
  const keep = (error) => {
    const described = errors.describe(error);
    if (state.error) console.error(described.stack);
    else state.error = described;
  };
  // Hết sạch bộ nhớ thì báo lỗi cũng không được; `finish` có thêm bộ nhớ nên sẽ báo.
  const report = (error) => {
    try {
      keep(error);
    } catch (problem) {
      if (!native.isMemoryFull()) throw problem;
    }
  };

  json.install();
  errors.setup({ ...input.script, isMemoryFull: native.isMemoryFull });
  require('#random').setSource(native.uuid);
  require('#bytes').setNative(native);
  require('#substitute').setDynamic(native.dynamic);

  const timers = createTimers(native, report);
  const modules = createModules(native, registryName, timers.api);
  expect.setup({ loadVendor: modules.loadVendor, warn: console.warn });
  const host = createHost(native);
  const scopes = createScopes(input);
  const tests = createTests(native, () => pm);
  const pm = createPm({ input, native, host, tests, scopes, state });

  const define = (key, value) => Object.defineProperty(globalThis, key, { value, writable: true, configurable: true });
  require('#intl').install({ zoneOffset: native.zoneOffset, warn: console.warn });
  define('console', console);
  define('pm', pm);
  define('require', modules.userRequire);
  define('atob', modules.userRequire('atob'));
  define('btoa', modules.userRequire('btoa'));
  for (const [name, run] of Object.entries(timers.api)) define(name, run);
  if (!/^\s*(['"])use sandbox2\1/.test(input.script.source)) require('#legacy').install({ input, pm, modules, state });

  const rejected = new Map();
  const failures = [];
  return {
    run(script) {
      script.call(globalThis).then(
        () => {
          state.done = true;
        },
        (error) => {
          state.done = true;
          report(error);
        },
      );
    },
    fire: timers.fire,
    // Còn phần nào của script đang chờ không, không kể timer.
    isUnfinished: () => !state.done || tests.isWaiting(),
    settle: host.settle,
    report,
    // Script không biên dịch được.
    fail(error, hasExtraBrace) {
      state.done = true;
      report(hasExtraBrace ? new SyntaxError("Unexpected token '}'") : error);
    },
    // Dùng khi chính việc báo lỗi bị hỏng.
    remember(error) {
      if (!native.isMemoryFull()) failures.push(error);
    },
    onRejection(promise, reason, isHandled) {
      if (isHandled) rejected.delete(promise);
      else rejected.set(promise, reason);
    },
    // Gọi khi hết job: Promise nào tới lúc này vẫn chưa có ai bắt lỗi thì là lỗi của script.
    reportRejections() {
      const reasons = [...rejected.values()];
      rejected.clear();
      reasons.forEach(report);
    },
    // `stopped` là lý do bị dừng giữa chừng, rỗng khi script tự xong. `stack` là nơi đang chạy lúc đó.
    finish(stopped, skipped, stack) {
      failures.forEach(report);
      if (native.isMemoryFull()) state.error ??= errors.OUT_OF_MEMORY;
      if (stopped) report(errors.make('TimeoutError', stopped, stack));
      if (!skipped) {
        // Hết bộ nhớ thì test đang chạy không ghi được kết quả, dù nó đã hỏng.
        const cause = state.error?.name === 'InternalError' ? state.error : undefined;
        const message = cause?.message ?? (stopped || 'test không bao giờ xong: hàm done() không được gọi, hoặc Promise không kết thúc');
        tests.failWaiting(errors.make(cause?.name ?? 'TimeoutError', message));
        if (state.legacyTests) tests.reportLegacy(state.legacyTests);
        if (!stopped && !state.done && !state.error) report(new Error('script đang chờ một Promise không bao giờ xong'));
      }
      return JSON.stringify({
        scopes: outcome.changedScopes(scopes, input),
        request: outcome.changedRequest(state, input.request),
        next: state.next,
        visualizer: state.visualizer,
        error: state.error,
      });
    },
  };
};
