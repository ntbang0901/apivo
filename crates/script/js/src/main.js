// Điểm vào. Rust gọi hàm này một lần cho mỗi môi trường, rồi gọi `start` cho từng script.
const json = require('#json');
const errors = require('#errors');
const expect = require('#expect');
const { createConsole } = require('#console');
const { createModules } = require('#modules');
const { sharedTimers } = require('#timers');
const { createScript } = require('#script');

module.exports = function open(native, registryName) {
  // Script trên cùng là script đang chạy. Script nằm dưới đang chờ `pm.execution.runRequest` mà nó gọi.
  const running = [];
  const current = () => running[running.length - 1];
  const console = createConsole(current);
  // Bản nằm trên globalThis, cho thư viện và cho mã lấy hàm qua `globalThis`.
  const timers = sharedTimers(current);

  json.install();
  errors.install(native);
  require('#random').setSource(native.uuid);
  require('#bytes').setNative(native);
  require('#substitute').setDynamic(native.dynamic);
  require('#substitute').setExpressions({ names: native.expressionNames, value: native.expression });
  require('#intl').install({ native, warn: console.warn });
  const modules = createModules(native, registryName, timers);
  expect.setup({ loadVendor: modules.loadVendor, warn: console.warn });

  const define = (key, value) => Object.defineProperty(globalThis, key, { value, writable: true, configurable: true });
  define('console', console);
  define('require', modules.userRequire);
  define('atob', modules.userRequire('atob'));
  define('btoa', modules.userRequire('btoa'));
  for (const [name, run] of Object.entries(timers)) define(name, run);

  let pristine;
  let globals;
  return {
    onRejection(promise, reason, isHandled) {
      current()?.onRejection(promise, reason, isHandled);
    },
    // Gọi khi các crate khác đã cài xong phần của họ.
    ready() {
      pristine = require('#pristine');
      globals = pristine.keepGlobals(['require']);
    },
    start(own, inputJson) {
      globals.restore();
      return pristine.withOriginals(() => {
        const input = JSON.parse(inputJson);
        const create = input.info.eventName === 'mock' ? require('#mock').createMock : createScript;
        const script = create({ native: own, input, modules, current, isMemoryFull: native.isMemoryFull });
        running.push(script);
        const { finish } = script.hooks;
        return {
          ...script.hooks,
          finish: (stopped, skipped, stack) => pristine.withOriginals(() => finish(stopped, skipped, stack)),
          addedGlobals: () => pristine.withOriginals(globals.added),
          leave() {
            running.length -= 1;
          },
        };
      });
    },
  };
};
