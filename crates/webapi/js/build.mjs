// Bundles the npm libraries into one file each under vendor/, with their licenses. Only run when a
// library version changes: npm ci && npm run build. "cargo build" only reads vendor/ and does not
// need Node.
import { build } from 'esbuild';
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(fileURLToPath(import.meta.url));
const modules = join(root, 'node_modules');
const libs = {
  assert: 'assert/build/assert.js',
  buffer: 'buffer/index.js',
  events: 'events/events.js',
  path: 'path-browserify/index.js',
  punycode: 'punycode/punycode.js',
  querystring: 'querystring-es3/index.js',
  stream: 'stream-browserify/index.js',
  string_decoder: 'string_decoder/lib/string_decoder.js',
  url: 'url/url.js',
  util: 'util/util.js',
  web_streams: 'web-streams-polyfill/dist/ponyfill.js',
};
// Libraries call each other through the crate's require(), so a whole context has one Buffer, one
// EventEmitter…
const shared = new Set(['assert', 'buffer', 'events', 'punycode', 'querystring', 'stream', 'string_decoder', 'util']);

// Two places where the buffer 6 package differs from Node: it has no "base64url", which scripts
// reading JWTs use a lot (decoding already accepts "-" and "_"); and parseInt("6g", 16) is 6, so a
// bad hex string still yields bytes instead of stopping.
const patchBuffer = source => {
  let output = 0, others = 0;
  const patched = source.replace(/( *)case 'base64':(\s*return base64Slice\(this, start, end\))?/g, (all, pad, slice) => {
    if (slice) output++;
    else others++;
    const body = slice ? slice + ".replace(/\\+/g, '-').replace(/\\//g, '_').replace(/=+$/, '')" : '';
    return pad + "case 'base64url':" + body + '\n' + all;
  });
  const hex = 'parseInt(string.substr(i * 2, 2), 16)';
  if (output !== 1 || others !== 3 || patched.split(hex).length !== 2) throw new Error('the code of the buffer package changed, review the patches');
  return patched.replace(hex, () => "/^[0-9a-f]{2}$/i.test(string.substr(i * 2, 2)) ? " + hex + ' : NaN');
};

const wiring = {
  name: 'wiring',
  setup(b) {
    b.onResolve({ filter: /.*/ }, args => {
      const name = args.path.replace(/\/$/, '');
      if (args.kind === 'entry-point') return;
      if (shared.has(name)) return { path: name, external: true };
      // The url package uses qs, which reads a[b]=1 into nested objects. Node reads it flat with
      // querystring.
      if (name === 'qs') return { path: 'qs', namespace: 'shim' };
      // The Node build of readable-stream asks for require('stream'), which is itself.
      if (/internal\/streams\/stream$/.test(name)) return { path: join(modules, 'readable-stream/lib/internal/streams/stream-browser.js') };
    });
    b.onLoad({ filter: /node_modules\/buffer\/index\.js$/ }, args => ({ contents: patchBuffer(readFileSync(args.path, 'utf8')) }));
    b.onLoad({ filter: /^qs$/, namespace: 'shim' }, () => ({
      contents: "const q = require('querystring'); exports.parse = s => q.parse(s); exports.stringify = o => q.stringify(o);",
      resolveDir: root,
    }));
  },
};

const out = join(root, 'vendor');
rmSync(out, { recursive: true, force: true });
mkdirSync(out);
const packages = new Set();
for (const [name, entry] of Object.entries(libs)) {
  const { metafile } = await build({
    entryPoints: [join(modules, entry)],
    outfile: join(out, name + '.js'),
    bundle: true,
    format: 'cjs',
    platform: 'neutral',
    mainFields: ['main'],
    target: 'es2022',
    // Keep function and class names: scripts and stack traces see them.
    minifySyntax: true,
    minifyWhitespace: true,
    legalComments: 'none',
    metafile: true,
    define: { 'process.env.NODE_ENV': '"production"', global: 'globalThis' },
    plugins: [wiring],
    logLevel: 'warning',
  });
  for (const file of Object.keys(metafile.inputs)) {
    const parts = join(process.cwd(), file).split(sep);
    const i = parts.lastIndexOf('node_modules');
    if (i > 0) packages.add(parts.slice(0, i + (parts[i + 1].startsWith('@') ? 3 : 2)).join(sep));
  }
}

// Names of the streams' internal fields, so web/streams.js can hide them.
const streams = join(out, 'web_streams.js');
const source = readFileSync(streams, 'utf8');
const fields = [...new Set(source.match(/(?<=\._)\w+(?=\s*=[^=])/g))].sort();
writeFileSync(streams, source + 'module.exports.fields=' + JSON.stringify(fields.map(f => '_' + f)) + ';\n');

const allowed = /^\(?(MIT|ISC|BSD-[23]-Clause|Apache-2\.0|0BSD|Zlib|Unlicense)\)?$/;
const texts = [...packages].sort().map(dir => {
  const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
  const { name, version } = pkg;
  // Old packages declare "licenses" as an array.
  const license = pkg.license ?? pkg.licenses?.map(l => l.type).join(' OR ');
  if (!allowed.test(license)) throw new Error('license not allowed: ' + name + ' ' + license);
  const file = readdirSync(dir).find(f => /^licen[sc]e/i.test(f));
  const text = file ? readFileSync(join(dir, file), 'utf8').trim() : null;
  if (!text) throw new Error('no license file found for ' + name);
  return '=== ' + name + ' ' + version + ' (' + license + ')\n\n' + text + '\n';
});
writeFileSync(join(out, 'LICENSES.txt'), texts.join('\n'));
