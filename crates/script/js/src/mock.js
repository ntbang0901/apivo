// The code of a mock: its own `pm`, a sandboxed `require`, a Node-like fake server and the request loop. The code runs
// inside a script that never finishes, so its globals survive between requests.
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
// On the same line as the file's first line, so line numbers in errors match what the author wrote.
const HEAD = '(function (module, exports, require, pm, console, process) {';

const isThenable = (value) => typeof value?.then === 'function';

function createMock({ native, input, modules, current }) {
  const state = { done: false, isOver: false, error: undefined, serving: false, server: undefined };
  // The request the running code belongs to. Timers and outside calls keep it, so after `await` it is still the same
  // session.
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

  // An error while handling a request: print it to that call's console and return 500 with the place.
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
      if (SANDBOXED.has(bare)) throw new Error(`require('${name}'): a mock runs in a sandbox and cannot open files or the network`);
      return /^\.{0,2}\//.test(name) ? load(from, name) : modules.userRequire(name);
    };
  }

  // A file next to the mock. Rust checks the path stays inside the `mocks` folder before reading.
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
      throw new Error(`${name} is not in the mock`);
    };
    const readOnly = (name) => {
      const scope = scopes.get(name);
      const refuse = () => {
        throw new Error('variables are read-only in a mock; keep data between calls with pm.state');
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
          if (!target) throw new TypeError('pm.mock.sendExample needs the res the code is handling');
          if (res.headersSent) throw new Error('a response was already sent, so the example cannot be sent');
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
        return Promise.reject(new TypeError(`pm.state.${method} needs a value that can be written as JSON`));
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

  // The `req` passed on keeps the raw body text, so matching loses no digits.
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

  // Returning `{ status, headers, body }` replaces calling `res`. Any other value still waits for `res.end()`, because
  // `(req, res) => setTimeout(…)` returns something too.
  function answer(res, out) {
    if (res.writableEnded || res.headersSent) return;
    const isPlain = out && Object.getPrototypeOf(out) === Object.prototype;
    if (!isPlain || !['status', 'headers', 'body'].some((key) => key in out)) {
      if (isPlain || typeof out === 'string' || Array.isArray(out)) {
        console.warn('the function returned a value that is not a response, so the mock still waits for res.end(); to return it, write return { body: … }');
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

  // Starts receiving requests. Calling again only replaces the handler.
  function serve(server) {
    state.handler =
      typeof server === 'function'
        ? server
        : (req, res) => {
            // `emit` does not return the listener's value, while the function given to `createServer` may return a response.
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
        else report(new Error('the code did not create a server: call http.createServer(...).listen(process.env.PORT) or set module.exports'));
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
