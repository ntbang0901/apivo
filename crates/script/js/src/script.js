// Một script: `pm` và các biến của riêng nó, cùng các hàm để Rust lái vòng lặp sự kiện.
const errors = require('#errors');
const { lazyGlobal } = require('#define');
const { createConsole } = require('#console');
const { createHost } = require('#host');
const { createPm, createScopes } = require('#pm');
const { createTests } = require('#tests');
const { createTimers, sharedTimers } = require('#timers');
const outcome = require('#outcome');

// Chạy ở giữa mã của người dùng, lúc các hàm có sẵn có thể đã bị một script trước đổi.
const { apply } = Reflect;
const { then } = Promise.prototype;

function createScript({ native, input, modules, current, isMemoryFull }) {
  const state = { done: false, isOver: false, error: undefined, next: undefined, visualizer: undefined, legacyTests: undefined };
  // Hàm mà script để lại cho script sau vẫn cầm `console` này. Lúc đó nó in cho script đang chạy.
  const console = createConsole(current);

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
      if (!isMemoryFull()) throw problem;
    }
  };

  errors.addSource(input.script);
  const timers = createTimers(native, report);
  const host = createHost(native);
  const script = { native, host, timers: timers.api, isOver: () => state.isOver };
  // Hàm mà script để lại (ví dụ `sleep`) làm việc cho script đang gọi nó. Script đang chờ `runRequest` cũng vậy: trong
  // lúc chờ, timer và trả lời của riêng nó không được xử lý.
  const worker = () => {
    const found = current();
    return found?.isOver() ? undefined : found;
  };
  const call = (kind, payload) => {
    const found = worker();
    // `runRequest` mang theo biến của `pm` đã xong nên không chuyển được: như Postman, nó không đi đâu và không có trả lời.
    if (!found || (kind === 'run' && state.isOver)) return new Promise(() => {});
    return found.host.call(kind, payload);
  };
  const scopes = createScopes(input, native);
  const tests = createTests(native);
  const pm = createPm({ input, native, host: { call }, current, scopes, state });

  // Những tên này không nằm trên globalThis mà do mã bọc đưa vào tầm nhìn của script, để mỗi script có bản của mình.
  const scope = Object.create(null);
  const define = (key, value) => Object.defineProperty(scope, key, { value, writable: true, configurable: true });
  define('pm', pm);
  define('console', console);
  for (const [name, run] of Object.entries(sharedTimers(worker, timers.api))) define(name, run);
  if (!/^\s*(['"])use sandbox2\1/.test(input.script.source)) {
    require('#legacy').install({ input, pm, modules, state, lazyGlobal: (key, make) => lazyGlobal(scope, key, make) });
  }

  // `this` ở ngoài cùng: thấy mọi thứ, nhưng gán vào nó thì không thành biến toàn cục.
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
      if (!isMemoryFull()) failures.push(error);
    },
    // Gọi khi hết job: Promise nào tới lúc này vẫn chưa có ai bắt lỗi thì là lỗi của script.
    reportRejections() {
      if (!rejected.size) return;
      const reasons = [...rejected.values()];
      rejected.clear();
      reasons.forEach(report);
    },
    // `stopped` là lý do bị dừng giữa chừng, rỗng khi script tự xong. `stack` là nơi đang chạy lúc đó.
    finish(stopped, skipped, stack) {
      if (isMemoryFull()) state.error = errors.OUT_OF_MEMORY;
      failures.forEach(report);
      if (stopped) report(errors.make('TimeoutError', stopped, stack));
      if (!skipped) {
        // Hết bộ nhớ thì test đang chạy không ghi được kết quả, dù nó đã hỏng.
        const cause = state.error?.name === 'InternalError' ? state.error : undefined;
        const message = cause?.message ?? (stopped || 'test không bao giờ xong: hàm done() không được gọi, hoặc Promise không kết thúc');
        tests.failWaiting(errors.make(cause?.name ?? 'TimeoutError', message));
        if (state.legacyTests) tests.reportLegacy(state.legacyTests);
        if (!stopped && !state.done && !state.error) report(new Error('script đang chờ một Promise không bao giờ xong'));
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
