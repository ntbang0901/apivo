// Runs one case with postman-runtime and records everything the user would see. postman.mjs opens this file in a
// separate process per case.
import { createReadStream, mkdtempSync, readFile, rmSync, stat, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startServer } from './server.mjs';
import { failure, isOwnAdvice, listed, printed, request, test, variables, withoutPort } from './shown.mjs';

if (!process.env.ORACLE) throw new Error('thiếu biến ORACLE, xem đầu file generate.mjs');
const load = createRequire(join(process.env.ORACLE, 'x.js'));
const runtime = load('postman-runtime');
const sdk = load('postman-collection');

process.once('message', async (given) => {
  const result = await run(given);
  process.send(result, () => process.exit(0));
});

async function run(given) {
  const { server, requests, real, port } = await startServer(given);
  const input = real(given);
  const [environment, globals] = [scope(input.environment), scope(input.globals)];
  const folder = mkdtempSync(join(tmpdir(), 's1post-'));
  for (const [name, content] of Object.entries(input.files ?? {})) writeFileSync(join(folder, name), content);
  const seen = await drive(input, { environment, globals, folder });
  rmSync(folder, { recursive: true });
  server.close();

  const expected = { requests: requests.map(request), ...seen, environment: variables(environment), globals: variables(globals) };
  return { ...given, environment: listed(given.environment), globals: listed(given.globals), expected: withoutPort(expected, port) };
}

const scope = (from) => new sdk.VariableScope({ values: listed(from) });

function drive(input, { environment, globals, folder }) {
  const collection = new sdk.Collection(input.collection);
  const seen = {
    items: [],
    tests: [],
    console: [],
    scriptErrors: [],
    networkErrors: [],
    visualizers: [],
    collection: variables(collection.variables),
  };
  const inFolder = (read) => (path, ...rest) => read(resolve(folder, path), ...rest);
  const options = {
    environment,
    globals,
    data: input.data,
    iterationCount: input.iterations,
    stopOnFailure: input.stopOnFailure,
    // The app and Newman enable useWhatWGUrlParser. Without it special URL characters are encoded differently.
    requester: { useWhatWGUrlParser: true, ...input.settings },
    timeout: { global: 60000, request: 10000, script: 5000 },
    fileResolver: { stat: inFolder(stat), readFile: inFolder(readFile), createReadStream: inFolder(createReadStream) },
    // The runtime does not find requests for pm.execution.runRequest itself; its host must.
    script: { requestResolver: (id, _options, callback) => callback(null, only(input.collection, id)) },
  };
  let current;
  const finished = (_error, _cursor, results) => {
    for (const { result } of results ?? []) {
      if (result?.collectionVariables) seen.collection = variables(result.collectionVariables);
      const { template, data = null, options: own = null } = result?.return?.visualizer ?? {};
      if (template === undefined) continue;
      // Each request has one view: of the last script run.
      if (seen.visualizers.at(-1)?.item === current) seen.visualizers.pop();
      seen.visualizers.push({ item: current, template, data, options: own });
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
            seen.tests.push(test(current, { name, status: skipped ? 'skipped' : passed ? 'passed' : 'failed', error }));
          }
        },
        console: (_cursor, level, ...values) => {
          if (!isOwnAdvice(level, values)) seen.console.push([level, ...values.map((value) => printed(value))]);
        },
        // Every script error arrives here, timer and Promise errors included. The prerequest and test results lack
        // those late errors, and add an AssertionFailure when stopOnFailure stops on a failed test.
        exception: (_cursor, error) => seen.scriptErrors.push({ item: current, ...failure(error) }),
        prerequest: finished,
        test: finished,
        // With a scriptId it is a pm.sendRequest request; its error was already given to the script.
        request: (error, cursor) => {
          if (error && !cursor.scriptId) seen.networkErrors.push({ item: current, code: error.code ?? null });
        },
        done: (error) => (error ? fail(error) : done(seen)),
      });
    });
  });
}

/** The collection keeps only the called request, with its folders, so it still inherits scripts, variables and auth. */
function only(collection, id) {
  const cut = (items) => {
    for (const item of items) {
      if (item.item) {
        const inner = cut(item.item);
        if (inner) return [{ ...item, item: inner }];
      } else if (item.id === id || item.name === id) {
        return [item];
      }
    }
    return undefined;
  };
  const item = cut(collection.item);
  return item && { ...collection, item };
}
