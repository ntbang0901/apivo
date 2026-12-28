// Reruns the cases with the real Newman and compares with postman-runtime's results in expected/. Users replace Newman with
// s1post in CI, so where Newman differs from the runtime must be known.
//
// Usage: in a temporary directory run `npm install newman@6.2.3`, then
//   NEWMAN=<that directory> node cross-newman.mjs [group names, or paths to files shaped like expected/ ...]
//
// Without names every group runs. Cases with a "newman" key have a known difference; once it disappears the tool says to
// remove the key. Newman has no run-wide settings except --ignore-redirects, so cases using other settings are skipped.
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { run, runAll } from './postman.mjs';
import { startServer } from './server.mjs';
import { failure, isOwnAdvice, printed, request, test, variables, withoutPort } from './shown.mjs';

if (!process.env.NEWMAN) throw new Error('thiếu biến NEWMAN, xem đầu file cross-newman.mjs');
const SELF = fileURLToPath(import.meta.url);
const EXPECTED = fileURLToPath(new URL('./expected/', import.meta.url));
const SCHEMA = 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json';

// One process per case, and the child process runs this same file.
if (process.send) process.once('message', async (given) => process.send(await record(given), () => process.exit(0)));
else await compareAll(process.argv.slice(2));

async function record(given) {
  const { server, requests, real, port } = await startServer(given);
  const input = real(given);
  const folder = mkdtempSync(join(tmpdir(), 's1post-'));
  for (const [name, content] of Object.entries(input.files ?? {})) writeFileSync(join(folder, name), content);
  const { summary, ...seen } = await drive(input, folder);
  rmSync(folder, { recursive: true });
  server.close();
  const after = { environment: variables(summary?.environment), globals: variables(summary?.globals) };
  return withoutPort({ requests: requests.map(request), ...seen, ...after }, port);
}

function drive(input, folder) {
  const { run: newman } = createRequire(join(process.env.NEWMAN, 'x.js'))('newman');
  const seen = { items: [], tests: [], console: [], scriptErrors: [], networkErrors: [] };
  const options = {
    collection: { info: { name: 'c', schema: SCHEMA }, ...input.collection },
    environment: { name: 'e', values: input.environment },
    globals: { name: 'g', values: input.globals },
    iterationData: input.data,
    iterationCount: input.iterations,
    bail: input.stopOnFailure ? ['failure'] : undefined,
    ignoreRedirects: input.settings?.followRedirects === false,
    reporters: [],
    timeoutRequest: 10000,
    timeoutScript: 5000,
    workingDir: folder,
  };
  let current;
  const finished = (_error, { executions }) => {
    for (const { result } of executions ?? []) {
      if (result?.collectionVariables) seen.collection = variables(result.collectionVariables);
    }
  };
  return new Promise((done) => {
    newman(options, (_error, summary) => done({ ...seen, summary }))
      .on('beforeItem', (_error, { cursor, item }) => {
        current = `${cursor.iteration} ${item.name}`;
        seen.items.push(current);
      })
      .on('assertion', (_error, { assertion: name, skipped, error }) => {
        seen.tests.push(test(current, { name, status: skipped ? 'skipped' : error ? 'failed' : 'passed', error }));
      })
      .on('console', (_error, { level, messages }) => {
        if (!isOwnAdvice(level, messages)) seen.console.push([level, ...messages.map((value) => printed(value))]);
      })
      .on('exception', (_error, { error }) => seen.scriptErrors.push({ item: current, ...failure(error) }))
      .on('prerequest', finished)
      .on('test', finished)
      .on('request', (error, { cursor }) => {
        if (error && !cursor.scriptId) seen.networkErrors.push({ item: current, code: error.code ?? null });
      });
  });
}

async function compareAll(names) {
  const groups = names.length ? names : readdirSync(EXPECTED).sort();
  const total = { ca: 0, khác: 0, 'khác đã biết': 0, 'bỏ qua': 0 };
  for (const given of groups) {
    const name = basename(given, '.json');
    const file = given.includes('/') ? given : join(EXPECTED, `${name}.json`);
    const cases = JSON.parse(readFileSync(file, 'utf8'));
    const runnable = cases.filter(({ settings = {} }) => Object.keys(settings).every((key) => key === 'followRedirects'));
    const results = await runAll(runnable, ({ expected, postman, ...given }) => run(given, SELF));
    total.ca += cases.length;
    total['bỏ qua'] += cases.length - runnable.length;
    for (const [at, one] of runnable.entries()) {
      const { value, reason } = results[at];
      const places = value ? differences({ ...one.expected, ...one.postman }, value) : [`  ${reason.message}`];
      if (!places.length && one.newman) console.log(`${name}: ${one.name}: không còn khác, bỏ khóa "newman" được`);
      if (!places.length) continue;
      total[one.newman ? 'khác đã biết' : 'khác'] += 1;
      if (!one.newman) console.log(`${name}: ${one.name}\n${places.join('\n')}`);
    }
  }
  console.log(Object.entries(total).map(([what, count]) => `${count} ${what}`).join(', '));
  if (total.khác) process.exitCode = 1;
}

/** The first difference of each part. Parts Newman does not record, such as pm.visualizer, are ignored. */
function differences(runtime, newman) {
  const found = [];
  for (const [part, list] of Object.entries(newman)) {
    const at = Array.from({ length: Math.max(list.length, runtime[part].length) }, (_, index) => index).find(
      (index) => JSON.stringify(list[index]) !== JSON.stringify(runtime[part][index]),
    );
    const cut = (value) => (JSON.stringify(value) ?? 'không có').slice(0, 400);
    if (at !== undefined) found.push(`  ${part}[${at}]\n    newman  ${cut(list[at])}\n    runtime ${cut(runtime[part][at])}`);
  }
  return found;
}
