// Regenerates the "postman" and "newman" parts of the JSON files next to this one, keeping the inputs.
//
//   node generate.mjs <folder with node_modules/postman-runtime> <folder with node_modules/newman> [file name]
//
// Versions used: postman-runtime 7.57.0, postman-collection 5.3.1, postman-url-encoder 3.0.8,
// newman 6.2.3. These packages are only run to get their output; they are not in the repository.
import { createRequire } from 'node:module';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import net from 'node:net';

const [runtimeDir, newmanDir] = process.argv.slice(2).map((dir) => resolve(dir));
const load = createRequire(join(runtimeDir, 'x.js'));
const sdk = load('postman-collection');
const encoder = load('postman-url-encoder');
const runtime = load('postman-runtime');
const newman = createRequire(join(newmanDir, 'x.js'))('newman');

const only = process.argv[4];
const update = async (name, change) => {
  if (only && name !== only) return;
  const path = new URL(name, import.meta.url);
  const data = JSON.parse(readFileSync(path, 'utf8'));
  await change(data);
  const { cases, ...head } = data;
  const lines = cases.map((c) => '    ' + JSON.stringify(c)).join(',\n');
  writeFileSync(path, JSON.stringify(head, null, 2).slice(0, -2) + ',\n  "cases": [\n' + lines + '\n  ]\n}\n');
};

const parts = (node) => ({
  scheme: node.protocol, auth: node.auth, host: node.hostname, port: node.port,
  path: node.pathname, query: node.search, hash: node.hash,
});
await update('url_parse.json', ({ cases }) => {
  for (const c of cases) {
    const url = new sdk.Url(c.input);
    c.postman = {
      parsed: url.toJSON(), text: url.toString(),
      wire: parts(encoder.toNodeUrl(url)), raw: parts(encoder.toNodeUrl(url, true)),
    };
  }
});

const heads = [];
const server = net.createServer((socket) => {
  let buffer = '';
  socket.on('error', () => {});
  socket.on('data', (chunk) => {
    buffer += chunk.toString('latin1');
    for (let end; (end = buffer.indexOf('\r\n\r\n')) >= 0; ) {
      const head = buffer.slice(0, end).split('\r\n');
      const get = (name) => head.find((l) => l.toLowerCase().startsWith(name + ':'))?.slice(name.length + 1).trim();
      const length = Number(get('content-length') ?? 0);
      if (buffer.length < end + 4 + length) return;
      heads.push({ line: head[0], get, body: buffer.slice(end + 4, end + 4 + length) });
      buffer = buffer.slice(end + 4 + length);
      socket.write('HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n');
    }
  });
});
await new Promise((ready) => server.listen(0, '127.0.0.1', ready));
const port = String(server.address().port);

// Runs each request once, with variables substituted, using a WHATWG-style URL reader as the app does.
const send = async (requests, values, useWhatWGUrlParser = true) => {
  heads.length = 0;
  const fill = (x) => JSON.parse(JSON.stringify(x).replaceAll('__PORT__', port));
  const errors = {};
  const collection = new sdk.Collection({
    info: { name: 'c' },
    item: requests.map(({ settings, ...request }, i) => ({
      name: String(i), protocolProfileBehavior: settings,
      request: { ...fill(request), header: [{ key: 'x-case', value: String(i) }] },
    })),
  });
  const environment = new sdk.VariableScope({ values: Object.entries(fill(values)).map(([key, value]) => ({ key, value })) });
  await new Promise((done) => new runtime.Runner().run(
    collection,
    { environment, requester: { useWhatWGUrlParser }, timeout: { global: 0, request: 3000, script: 0 } },
    (error, run) => run.start({
      request: (e, cursor, response, request, item) => { if (e) errors[item.name] = e.message; },
      done,
    }),
  ));
  return requests.map((_, i) => ({ head: heads.find((h) => h.get('x-case') === String(i)), error: errors[i] }));
};

// The new processor is what the reference sends with today. The old one is the runtime's remaining option.
for (const [name, isNew] of [['url_sent.json', true], ['url_old.json', false]]) await update(name, async ({ cases, values }) => {
  const sent = await send(cases.map(({ input, encode }) => ({ method: 'GET', url: input, settings: encode === false ? { disableUrlEncoding: true } : undefined })), values, isNew);
  cases.forEach((c, i) => {
    const { head, error } = sent[i];
    const basic = head?.get('authorization')?.replace('Basic ', '');
    c.postman = head
      ? { target: head.line.split(' ')[1].replaceAll(port, '__PORT__'), host: head.get('host').replaceAll(port, '__PORT__'), basic: basic && Buffer.from(basic, 'base64').toString() }
      : { error: (error ?? 'server not reached').replaceAll(port, '__PORT__') };
  });
});

await update('substitute.json', async ({ cases, values }) => {
  const sent = await send(cases.map(({ input }) => ({ method: 'POST', url: 'http://127.0.0.1:__PORT__/', body: { mode: 'raw', raw: input } })), values);
  cases.forEach((c, i) => { c.postman = Buffer.from(sent[i].head.body, 'latin1').toString(); });
});
server.close();

const dir = mkdtempSync(join(tmpdir(), 'rows-'));
await update('rows.json', async ({ cases }) => {
  const print = 'const o = pm.iterationData ? pm.iterationData.toObject() : {}; console.log("ROW" + JSON.stringify(Object.keys(o).map(k => [k, o[k]])))';
  for (const c of cases) {
    const file = join(dir, 'rows.' + c.format);
    writeFileSync(file, c.input);
    c.newman = await new Promise((done) => {
      const rows = [];
      newman.run({
        collection: { info: { name: 'c' }, item: [{ name: 'a', request: 'http://127.0.0.1:1/', event: [{ listen: 'prerequest', script: { exec: [print, 'pm.execution.skipRequest()'] } }] }] },
        iterationData: file, reporters: [],
      }, (error) => done(error ? { error: error.message.split('\n').pop().trim() } : { rows }))
        .on('console', (_, { messages }) => { if (String(messages[0]).startsWith('ROW')) rows.push(JSON.parse(messages[0].slice(3))); });
    });
  }
});
rmSync(dir, { recursive: true });
process.exit(0);
