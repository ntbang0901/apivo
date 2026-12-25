// Chạy một collection bằng postman-runtime và ghi lại mọi thứ mà người dùng thấy được.
import { createReadStream, mkdtempSync, readFile, readFileSync, rmSync, stat, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startServer } from './server.mjs';

if (!process.env.ORACLE) throw new Error('thiếu biến ORACLE, xem đầu file generate.mjs');
const load = createRequire(join(process.env.ORACLE, 'x.js'));
const runtime = load('postman-runtime');
const sdk = load('postman-collection');
// File này viết cho QuickJS theo kiểu CommonJS, còn thư mục của nó khai báo là ES module.
const inspect = { exports: {} };
new Function('module', readFileSync(new URL('../../../script/js/src/inspect.js', import.meta.url), 'utf8'))(inspect);
const { encode } = inspect.exports;

// Cổng do hệ điều hành cấp nên mỗi lần một khác; ghi ra file thì đổi thành số cố định.
const PORT = '4242';

export async function run(test) {
  const { server, requests, port } = await startServer(test.replies ?? {});
  const input = JSON.parse(JSON.stringify(test).replaceAll('__BASE__', `http://127.0.0.1:${port}`));
  const environment = scope(input.environment);
  const globals = scope(input.globals);
  const before = { environment: listed(environment), globals: listed(globals) };
  const folder = mkdtempSync(join(tmpdir(), 's1post-'));
  for (const [name, content] of Object.entries(input.files ?? {})) writeFileSync(join(folder, name), content);
  const seen = await drive(input, { environment, globals, folder });
  rmSync(folder, { recursive: true });
  server.close();

  const expected = {
    requests: requests.map(shown),
    ...seen,
    environment: variables(environment),
    globals: variables(globals),
  };
  return JSON.parse(JSON.stringify({ ...input, ...before, expected }).replaceAll(String(port), PORT));
}

function drive(input, { environment, globals, folder }) {
  const collection = new sdk.Collection(input.collection);
  const seen = { items: [], tests: [], console: [], scriptErrors: [], networkErrors: [], collection: variables(collection.variables) };
  const inFolder = (read) => (path, ...rest) => read(resolve(folder, path), ...rest);
  const options = {
    environment,
    globals,
    data: input.data,
    iterationCount: input.iterations,
    stopOnFailure: input.stopOnFailure,
    // App và Newman đều bật useWhatWGUrlParser. Thiếu nó thì ký tự đặc biệt trong URL được mã hóa theo cách khác.
    requester: { useWhatWGUrlParser: true, ...input.settings },
    timeout: { global: 60000, request: 10000, script: 5000 },
    fileResolver: { stat: inFolder(stat), readFile: inFolder(readFile), createReadStream: inFolder(createReadStream) },
  };
  let current;
  const finished = (_error, _cursor, results) => {
    for (const { error, result } of results ?? []) {
      if (error) seen.scriptErrors.push({ item: current, ...failure(error) });
      if (result?.collectionVariables) seen.collection = variables(result.collectionVariables);
    }
  };
  return new Promise((done, fail) => {
    new runtime.Runner().run(collection, options, (fatal, running) => {
      if (fatal) return fail(fatal);
      running.start({
        beforeItem: (_error, cursor, item) => {
          current = `${cursor.iteration} ${item.name}`;
          seen.items.push(current);
        },
        assertion: (_cursor, list) => {
          for (const { name, passed, skipped, error } of list) {
            seen.tests.push({ item: current, name, status: skipped ? 'skipped' : passed ? 'passed' : 'failed', error: error && failure(error) });
          }
        },
        console: (_cursor, level, ...values) => {
          // Cảnh báo "sắp bỏ" của Postman không có nghĩa gì với s1post.
          if (!(level === 'warn' && String(values[0]).startsWith('Using "'))) seen.console.push([level, ...values.map((value) => encode(value))]);
        },
        prerequest: finished,
        test: finished,
        // Có scriptId là request do pm.sendRequest gửi; lỗi của nó đã đưa cho script.
        request: (error, cursor) => {
          if (error && !cursor.scriptId) seen.networkErrors.push({ item: current, code: error.code ?? null });
        },
        done: (error) => (error ? fail(error) : done(seen)),
      });
    });
  });
}

const failure = (error) => ({ name: error.name ?? 'Error', message: error.message ?? String(error) });

function scope(from) {
  const values = Array.isArray(from) ? from : Object.entries(from ?? {}).map(([key, value]) => ({ key, value }));
  return new sdk.VariableScope({ values });
}

function listed(list) {
  const all = Array.isArray(list) ? list : (list?.values ?? list)?.all?.() ?? [];
  return all.map(({ key, value, disabled }) => ({ key, value, ...(disabled && { disabled }) }));
}

function variables(list) {
  return listed(list).map((variable) => ({ ...variable, value: variable.value ?? null }));
}

// Bỏ những phần ngẫu nhiên hoặc mang tên của từng chương trình.
export function shown({ line, headers, body }) {
  const type = headers.find(([name]) => name.toLowerCase() === 'content-type')?.[1] ?? '';
  const boundary = /boundary="?([^";]+)/.exec(type)?.[1];
  const skipped = ['user-agent', 'postman-token', ...(boundary ? ['content-length'] : [])];
  const hide = (text) => (boundary ? text.replaceAll(boundary, '__BOUNDARY__') : text);
  const text = body.toString();
  return {
    line,
    headers: headers.filter(([name]) => !skipped.includes(name.toLowerCase())).map(([name, value]) => [name, hide(value)]),
    body: Buffer.from(text).equals(body) ? hide(text) : { base64: body.toString('base64') },
  };
}
