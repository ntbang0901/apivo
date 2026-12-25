// Chạy mọi script trong cases/ bằng postman-runtime rồi ghi kết quả vào expected/. cargo test chỉ đọc expected/.
//
// Cách dùng: ở một thư mục tạm, chạy `npm install postman-runtime@7.57.0 postman-collection@5.3.1`, rồi
//   ORACLE=<thư mục tạm đó> node generate.mjs [tên nhóm...]
//
// Mỗi file trong cases/ là một nhóm. Một script bắt đầu bằng dòng `//// tên`, theo sau là các dòng tùy chọn
// `//: khóa: JSON`:
//   phase        "test" (mặc định) hoặc "prerequest"
//   request      request v2.1; "__BASE__" là địa chỉ của server ghi lại request
//   reply        response cho request chính: {status, reason, headers, body | bodyBase64}
//   replies      response cho pm.sendRequest, theo đường dẫn
//   environment, globals, variables (của collection), data
//   ours         ghi đè phần kết quả mà s1post cố ý làm khác; phải có `why`
//   why          lý do làm khác
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const oracle = process.env.ORACLE;
if (!oracle) throw new Error('thiếu biến ORACLE');
const load = createRequire(join(oracle, 'x.js'));
const runtime = load('postman-runtime');
const sdk = load('postman-collection');
const inspect = { exports: {} };
new Function('module', 'exports', readFileSync(join(here, '../../js/src/inspect.js'), 'utf8'))(inspect, inspect.exports);
const { encode } = inspect.exports;

// Cổng do hệ điều hành cấp nên mỗi lần một khác; ghi ra file thì đổi thành số cố định.
const PORT = '4242';
const REFUSED = 'http://127.0.0.1:1/';
const DEFAULT_REPLY = { status: 200, headers: [['Content-Type', 'application/json']], body: '{"ok":true}' };
const REASONS = { 200: 'OK', 201: 'Created', 204: 'No Content', 301: 'Moved Permanently', 400: 'Bad Request', 401: 'Unauthorized', 404: 'Not Found', 500: 'Internal Server Error' };

function parseCases(text) {
  const cases = [];
  for (const line of text.split('\n')) {
    const title = /^\/\/\/\/ (.+)$/.exec(line);
    const option = /^\/\/: (\w+): (.+)$/.exec(line);
    if (title) cases.push({ name: title[1].trim(), options: {}, lines: [] });
    else if (option) cases.at(-1).options[option[1]] = JSON.parse(option[2]);
    else cases.at(-1)?.lines.push(line);
  }
  return cases.map(({ name, options, lines }) => ({ name, phase: 'test', ...options, script: lines.join('\n').trimEnd() }));
}

// Viết thẳng ra dây thay vì dùng node:http, để response chỉ có đúng những header đã cho.
function startServer(replies) {
  const server = createServer((socket) => {
    let waiting = Buffer.alloc(0);
    socket.on('error', () => {});
    socket.on('data', (chunk) => {
      waiting = Buffer.concat([waiting, chunk]);
      for (;;) {
        const end = waiting.indexOf('\r\n\r\n');
        if (end < 0) return;
        const head = waiting.subarray(0, end).toString('latin1');
        const size = Number(/^content-length: *(\d+)/im.exec(head)?.[1] ?? 0);
        if (waiting.length < end + 4 + size) return;
        waiting = waiting.subarray(end + 4 + size);
        const path = head.split(' ')[1].split('?')[0];
        const { status, reason, headers, bodyBase64 } = reply(replies[path] ?? { status: 404 });
        const lines = [`HTTP/1.1 ${status} ${reason}`, ...headers.map(([name, value]) => `${name}: ${value}`), '', ''];
        socket.write(Buffer.concat([Buffer.from(lines.join('\r\n')), Buffer.from(bodyBase64, 'base64')]));
      }
    });
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      resolve({ server, base: `http://127.0.0.1:${port}`, port });
    });
  });
}

const failure = (error) => (error ? { name: error.name ?? 'Error', message: error.message ?? String(error) } : null);
const variables = (list) => (Array.isArray(list) ? list : (list?.values ?? [])).map((v) => ({ key: v.key, value: json(v.value), ...(v.disabled ? { disabled: true } : {}) }));
const json = (value) => (value === undefined || typeof value === 'function' ? null : JSON.parse(JSON.stringify(value)));
const cookieView = (c) => ({ name: c.name, value: c.value, domain: c.domain, hostOnly: c.hostOnly, path: c.path, expires: c.expires ? Math.floor(new Date(c.expires) / 1000) : null, secure: c.secure, httpOnly: c.httpOnly });
const reply = (r) => {
  const body = r.bodyBase64 ? Buffer.from(r.bodyBase64, 'base64') : Buffer.from(r.body ?? '');
  return { status: r.status ?? 200, reason: r.reason ?? REASONS[r.status ?? 200] ?? '', headers: [...(r.headers ?? []), ['Content-Length', String(body.length)]], bodyBase64: body.toString('base64') };
};

async function run(test) {
  const main = test.reply ?? DEFAULT_REPLY;
  const { server, base, port } = await startServer({ '/x': main, ...test.replies });
  const input = JSON.parse(JSON.stringify(test).replaceAll('__BASE__', base).replaceAll('__PORT__', String(port)));
  const request = input.request ?? { method: 'GET', url: `${base}/x` };
  const event = [{ listen: input.phase, script: { type: 'text/javascript', exec: input.script.split('\n') } }];
  const list = (from) => (Array.isArray(from) ? from : Object.entries(from ?? {}).map(([key, value]) => ({ key, value })));
  const scope = (from, name) => new sdk.VariableScope({ name, values: list(from) });
  const collection = new sdk.Collection({ info: { name: 'c' }, variable: list(input.variables), item: [{ id: 'r1', name: 'req', event, request }] });
  const environment = scope(input.environment, 'env-name');
  const globals = scope(input.globals, 'globals-name');
  const before = { environment: variables(environment), globals: variables(globals), collection: variables(list(input.variables)), data: variables(list(input.data)) };
  const seen = { tests: [], console: [], error: null, sent: [], request: null, result: null, response: null, seenRequest: null, cookies: [] };

  await new Promise((resolve, reject) => {
    // App và Newman đều bật useWhatWGUrlParser. Thiếu nó thì ký tự đặc biệt trong URL được mã hóa theo cách khác.
    const options = { environment, globals, data: input.data && [input.data], requester: { useWhatWGUrlParser: true }, timeout: { global: 20000, request: 10000, script: 4000 } };
    new runtime.Runner().run(collection, options, (fatal, running) => {
      if (fatal) return reject(fatal);
      const done = (error, _cursor, results) => {
        for (const item of results ?? []) {
          seen.result = item.result;
          seen.error ??= failure(item.error);
        }
      };
      running.start({
        beforeRequest(_error, cursor, sending) {
          if (cursor.scriptId) seen.sent.push(sending.toJSON());
          else seen.request = sending.toJSON();
        },
        assertion: (_cursor, all) => all.forEach((a) => seen.tests.push({ index: a.index, name: a.name, status: a.skipped ? 'skipped' : a.passed ? 'passed' : 'failed', error: failure(a.error) })),
        console: (_cursor, level, ...values) => {
          // Cảnh báo "sắp bỏ" của Postman không có nghĩa gì với s1post.
          if (!(level === 'warn' && String(values[0]).startsWith('Using "'))) seen.console.push([level, ...values.map((value) => encode(value))]);
        },
        exception: (_cursor, error) => {
          seen.error ??= failure(error);
        },
        prerequest: done,
        test: done,
        response(_error, _cursor, response, sent, _item, cookies) {
          if (!response) return;
          seen.response = response;
          seen.seenRequest = sent.toJSON();
          seen.cookies = (cookies ?? []).map(cookieView);
        },
        done: (error) => (error ? reject(error) : resolve()),
      });
    });
  });
  server.close();

  const { result, response } = seen;
  const returned = result?.return ?? {};
  const isTest = input.phase === 'test';
  const out = {
    name: test.name,
    phase: test.phase,
    script: input.script,
    context: {
      scopes: before,
      request: isTest ? seen.seenRequest : request,
      cookies: isTest ? seen.cookies : [],
      response: isTest && response ? { ...reply(main), timeMs: 12 } : null,
    },
    replies: Object.fromEntries(Object.entries(input.replies ?? {}).map(([path, r]) => [path, reply(r)])),
    expected: {
      tests: seen.tests.sort((a, b) => a.index - b.index),
      console: seen.console,
      error: seen.error,
      scopes: {
        local: variables(result?._variables),
        environment: variables(environment),
        globals: variables(globals),
        collection: variables(result?.collectionVariables),
      },
      request: isTest ? null : seen.request,
      sent: seen.sent,
      next: 'nextRequest' in returned ? { to: returned.nextRequest } : null,
      visualizer: json(returned.visualizer),
    },
  };
  if (test.ours) {
    if (!test.why) throw new Error(`${test.name}: có "ours" thì phải có "why"`);
    out.why = test.why;
    out.postman = Object.fromEntries(Object.keys(test.ours).map((key) => [key, out.expected[key]]));
    Object.assign(out.expected, input.ours);
  }
  // Giá trị ngẫu nhiên thì ghi cố định, để sinh lại không làm đổi file.
  const token = /("Postman-Token","value":")[^"]+/g;
  return JSON.parse(JSON.stringify(out).replaceAll(String(port), PORT).replace(token, '$1token'));
}

const only = process.argv.slice(2);
mkdirSync(join(here, 'expected'), { recursive: true });
let total = 0;
for (const file of readdirSync(join(here, 'cases')).sort()) {
  const group = file.replace(/\.js$/, '');
  if (only.length && !only.includes(group)) continue;
  const results = [];
  for (const test of parseCases(readFileSync(join(here, 'cases', file), 'utf8'))) {
    try {
      results.push(await run(test));
    } catch (error) {
      throw new Error(`${group}/${test.name}: ${error.stack ?? error}`);
    }
  }
  total += results.length;
  writeFileSync(join(here, 'expected', `${group}.json`), `${JSON.stringify(results, null, 1)}\n`);
}
console.log(`Đã chạy ${total} script. Địa chỉ không nối được dùng trong script: ${REFUSED}`);
process.exit(0);
