// Code của một mock: `pm` riêng, `require` trong hộp cát, server giả kiểu Node và vòng nhận request. Code chạy
// trong một script không bao giờ xong, nên biến toàn cục của nó còn nguyên giữa các request.
const errors = require('#errors');
const { createConsole } = require('#console');
const { createDatasets } = require('#datasets');
const { createHost } = require('#host');
const { createScopes } = require('#pm');
const { createTests, createTestFunction } = require('#tests');
const { createTimers, sharedTimers } = require('#timers');
const { createRequest, createResponse, STATUS_CODES } = require('#mock/http');

const SANDBOXED = new Set([
  'child_process', 'cluster', 'dgram', 'dns', 'fs', 'fs/promises', 'http2', 'https', 'inspector', 'module', 'net',
  'os', 'process', 'readline', 'repl', 'tls', 'vm', 'worker_threads',
]);
// Nằm cùng dòng với dòng đầu của file để số dòng trong lỗi đúng như người viết.
const HEAD = '(function (module, exports, require, pm, console, process) {';

const isThenable = (value) => typeof value?.then === 'function';

function createMock({ native, input, modules, current }) {
  const state = { done: false, isOver: false, error: undefined, serving: false, server: undefined };
  // Request mà đoạn code đang chạy thuộc về. Timer và lời gọi ra ngoài giữ lại nó, nên sau `await` vẫn
  // đúng phiên.
  let call;
  const console = createConsole(current);
  const host = createHost(native, (run) => {
    const at = call;
    return (value) => {
      call = at;
      run(value);
    };
  });
  const scopes = createScopes(input, native);
  const tests = createTests(native);
  const perform = (operation, bytes) =>
    JSON.parse(bytes === undefined ? native.mock(JSON.stringify(operation)) : native.mock(JSON.stringify(operation), bytes));
  const tell = (id) => perform({ op: 'current', id });

  const report = (error) => {
    const described = errors.describe(error);
    if (state.serving || state.error) console.error(described.stack);
    else state.error = described;
  };

  // Lỗi khi đang lo một request: ghi ra console của lời gọi đó và trả 500 kèm chỗ lỗi.
  function crash(target, error) {
    const { message, name, stack } = errors.describe(error);
    tell(target?.id ?? null);
    console.error(stack);
    const at = stack.split('\n')[1]?.replace(/^\s*at (?:.*\()?/, '').replace(/\)$/, '');
    target?.res.fail({ message: name === 'Error' ? message : `${name}: ${message}`, at });
    tell(null);
  }

  const timers = createTimers(native, report);
  const bound = (run) => {
    if (typeof run !== 'function') return run;
    const at = call;
    return (...args) => {
      call = at;
      try {
        run(...args);
      } catch (error) {
        crash(at, error);
      }
    };
  };
  const api = { ...timers.api };
  for (const name of ['setTimeout', 'setInterval', 'setImmediate']) api[name] = (run, ...rest) => timers.api[name](bound(run), ...rest);
  Object.defineProperty(api.setTimeout, 'unref', { value: timers.api.setTimeout.unref });

  const port = Number(input.request.port);
  const process = { env: { PORT: String(port) }, nextTick: (run, ...args) => Promise.resolve().then(bound(() => run(...args))) };
  const http = {
    STATUS_CODES,
    createServer(options, handler) {
      const { EventEmitter } = modules.userRequire('events');
      const server = new EventEmitter();
      const run = typeof options === 'function' ? options : handler;
      if (run) server.on('request', run);
      server.listen = (...args) => {
        serve(server);
        const ready = args.find((one) => typeof one === 'function');
        if (ready) Promise.resolve().then(ready);
        return server;
      };
      server.address = () => ({ port, address: '127.0.0.1' });
      server.close = () => server;
      state.server = server;
      return server;
    },
  };

  const pm = createMockPm();
  const main = { exports: {} };
  const loaded = new Map();

  function requireFrom(from) {
    return (request) => {
      const name = String(request);
      const bare = name.replace(/^node:/, '');
      if (bare === 'http') return http;
      if (SANDBOXED.has(bare)) throw new Error(`require('${name}'): mock chạy trong hộp cát, không mở được file hay mạng`);
      return /^\.{0,2}\//.test(name) ? load(from, name) : modules.userRequire(name);
    };
  }

  // File cạnh mock. Rust kiểm tra đường dẫn không ra ngoài thư mục `mocks` rồi mới đọc.
  function load(from, name) {
    const { path, code, value } = perform({ op: 'require', from, name });
    const known = loaded.get(path);
    if (known) return known.exports;
    const module = { exports: value };
    loaded.set(path, module);
    if (code === undefined) return value;
    module.exports = {};
    errors.addSource({ file: path, source: code, columnsBefore: HEAD.length });
    try {
      const run = native.compile(path, `${HEAD}${code}\n})`);
      run.call(module.exports, module, module.exports, requireFrom(path), pm, console, process);
    } catch (error) {
      loaded.delete(path);
      throw error;
    }
    return module.exports;
  }

  function createMockPm() {
    const absent = (name) => () => {
      throw new Error(`${name} không có trong mock`);
    };
    const readOnly = (name) => {
      const scope = scopes.get(name);
      const refuse = () => {
        throw new Error('biến chỉ đọc trong mock; giữ dữ liệu giữa các lần gọi bằng pm.state');
      };
      return {
        get: (key) => scope.get(key),
        has: (key) => scope.has(key),
        toObject: () => scope.toObject(),
        replaceIn: (text) => scope.replaceIn(text),
        set: refuse,
        unset: refuse,
        clear: refuse,
      };
    };
    const made = {
      environment: readOnly('environment'),
      collectionVariables: readOnly('collection'),
      globals: readOnly('globals'),
      variables: readOnly('local'),
      datasets: createDatasets(host, { read: () => require('#outcome').changedScopes(scopes) }),
      state: createState(),
      mock: {
        matchRequest(ref, req) {
          const request = { method: req?.method, url: req?.url, body: raw.get(req) ?? JSON.stringify(req?.body) };
          return perform({ op: 'match', ref: String(ref), request }).matched;
        },
        sendExample(ref, res) {
          const target = owners.get(res);
          if (!target) throw new TypeError('pm.mock.sendExample cần res mà code đang lo');
          if (res.headersSent) throw new Error('đã trả lời rồi nên không gửi ví dụ được nữa');
          target.sendExample(String(ref));
        },
      },
    };
    const test = createTestFunction(current, () => made);
    Object.defineProperty(made, 'test', { value: test, enumerable: true });
    Object.defineProperty(made, 'expect', { get: () => require('#expect').chai().expect, enumerable: true });
    for (const name of ['sendRequest', 'vault', 'cookies']) {
      Object.defineProperty(made, name, { get: absent(`pm.${name}`) });
    }
    return made;
  }

  function createState() {
    const run = (method, key, value) => {
      try {
        const name = key === undefined ? undefined : String(key);
        const operation = { op: 'state', id: call?.id ?? null, session: call?.session ?? '', method, key: name, value };
        return Promise.resolve(perform(operation).value);
      } catch (error) {
        return Promise.reject(error);
      }
    };
    const stored = (method, key, value) => {
      if (value === undefined || typeof value === 'function') {
        return Promise.reject(new TypeError(`pm.state.${method} cần giá trị ghi được thành JSON`));
      }
      return run(method, key, value);
    };
    return {
      get: (key) => run('get', key),
      set: (key, value) => stored('set', key, value),
      delete: (key) => run('delete', key),
      has: (key) => run('has', key),
      keys: () => run('keys'),
      size: () => run('size'),
      clear: () => run('clear'),
      toObject: () => run('toObject'),
      increment: (key, delta = 1) => run('increment', key, Number(delta)),
      push: (key, item) => stored('push', key, item),
      addToSet: (key, item) => stored('addToSet', key, item),
    };
  }

  // `req` gửi tới giữ chữ gốc của body, để so khớp không mất chữ số.
  const raw = new WeakMap();
  const owners = new WeakMap();

  function exchange(value, handle, size) {
    const { id } = value;
    const { req, text } = createRequest({ modules, call: value, handle, size });
    const send = (part, bytes) => perform({ op: 'respond', id, ...part }, bytes);
    const { res, headerList } = createResponse({ modules, send });
    if (size && !value.tooLarge) raw.set(req, text());
    const target = { id, res, session: value.session };
    owners.set(res, {
      sendExample: (ref) => {
        perform({ op: 'example', id, ref, headers: headerList() });
        res.abandon();
      },
    });
    return { target, req, res };
  }

  // Trả về `{ status, headers, body }` thay cho gọi `res`. Giá trị khác thì vẫn đợi `res.end()`, vì
  // `(req, res) => setTimeout(…)` cũng trả về một thứ gì đó.
  function answer(res, out) {
    if (res.writableEnded || res.headersSent) return;
    const isPlain = out && Object.getPrototypeOf(out) === Object.prototype;
    if (!isPlain || !['status', 'headers', 'body'].some((key) => key in out)) {
      if (isPlain || typeof out === 'string' || Array.isArray(out)) {
        console.warn('hàm trả về một giá trị không phải câu trả lời nên mock vẫn đợi res.end(); muốn trả nó thì viết return { body: … }');
      }
      return;
    }
    const { status = 200, headers = {}, body } = out;
    res.writeHead(status, headers);
    const isData = typeof body === 'string' || ArrayBuffer.isView(body) || body instanceof ArrayBuffer;
    if (body === undefined || isData) {
      res.end(body);
      return;
    }
    if (!res.hasHeader('content-type')) res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify(body));
  }

  function handle(value, body, size) {
    const { target, req, res } = exchange(value, body, size);
    call = target;
    const settle = (out) => {
      try {
        answer(res, out);
      } catch (error) {
        crash(target, error);
      }
    };
    tell(target.id);
    try {
      const out = state.handler(req, res);
      if (isThenable(out)) out.then(settle, (error) => crash(target, error));
      else settle(out);
    } catch (error) {
      crash(target, error);
    }
    tell(null);
  }

  // Bắt đầu nhận request. Gọi lại thì chỉ đổi hàm xử lý.
  function serve(server) {
    state.handler =
      typeof server === 'function'
        ? server
        : (req, res) => {
            // `emit` không trả về giá trị của hàm nghe, mà hàm truyền cho `createServer` được phép trả câu trả lời.
            const [first, ...more] = server.listeners('request');
            const out = first?.call(server, req, res);
            for (const run of more) run.call(server, req, res);
            return out;
          };
    if (state.serving) return;
    state.serving = true;
    const next = () =>
      host.call('mock', {}).then(({ value, body, size }) => {
        if (!value.ping) handle(value, body, size);
        next();
      }, report);
    next();
  }

  errors.addSource(input.script);
  const scope = {
    pm,
    console,
    process,
    require: requireFrom(input.script.file),
    module: main,
    exports: main.exports,
    ...sharedTimers(() => ({ timers: api }), api),
  };
  const self = Object.create(globalThis, Object.getOwnPropertyDescriptors(scope));

  const rejected = new Map();
  const failures = [];
  const hooks = {
    run(wrapper) {
      const finished = () => {
        state.done = true;
        if (state.serving) return;
        const exported = typeof main.exports === 'function' ? main.exports : undefined;
        if (state.server || exported) serve(state.server ?? exported);
        else report(new Error('code chưa tạo server: gọi http.createServer(...).listen(process.env.PORT) hoặc gán module.exports'));
      };
      const failed = (error) => {
        state.done = true;
        report(error);
      };
      wrapper(scope).apply(self).then(finished, failed);
    },
    fire: timers.fire,
    isUnfinished: () => !state.done || tests.isWaiting(),
    settle: host.settle,
    report,
    fail(error, hasExtraBrace) {
      state.done = true;
      report(hasExtraBrace ? new SyntaxError("Unexpected token '}'") : error);
    },
    remember(error) {
      failures.push(error);
    },
    reportRejections() {
      if (!rejected.size) return;
      const reasons = [...rejected.values()];
      rejected.clear();
      reasons.forEach(report);
    },
    finish(stopped, skipped, stack) {
      failures.forEach(report);
      if (stopped) report(errors.make('TimeoutError', stopped, stack));
      state.isOver = true;
      return JSON.stringify({ error: state.error });
    },
  };

  return {
    native,
    host,
    timers: api,
    tests,
    hooks,
    isOver: () => state.isOver,
    onRejection(promise, reason, isHandled) {
      if (isHandled) rejected.delete(promise);
      else rejected.set(promise, reason);
    },
  };
}

module.exports = { createMock };
