// Regenerates the expected results in tests/fixtures by running the same code in Node. Usage: node
// tests/generate.mjs (needs Node 26 or newer, no packages to install)
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const read = f => readFileSync(join(here, f), 'utf8');
const prelude = read('support/prelude.js') + '\nconst KEYS = ' + read('support/keys.json') + ';\n';
const require = createRequire(import.meta.url);
const run = (body, args) => new Function('require', ...Object.keys(args), prelude + body)(require, ...Object.values(args));
// The timer of AbortSignal.timeout does not keep Node alive, so another timer is needed for that.
const alive = setInterval(() => {}, 1000);
process.on('warning', () => {});

for (const file of readdirSync(join(here, 'cases')).sort()) {
  const out = {};
  for (const block of read('cases/' + file).split(/^\/\/# /m).slice(1)) {
    const name = block.slice(0, block.indexOf('\n')).trim();
    if (name in out) throw new Error('duplicate name: ' + name);
    // A "//=" line records the standard's result for a case where Node differs; the "//!" line
    // right above it says why.
    const fixed = block.match(/^\/\/= (.*)$/m);
    out[name] = fixed ? fixed[1] : await run('return (async () => {' + block.slice(block.indexOf('\n')) + '\n})().then(show, e => "THROW " + show(e))', {});
  }
  writeFileSync(join(here, 'fixtures', file.replace(/\.js$/, '.json')), JSON.stringify(out, null, 1) + '\n');
}

const urls = JSON.parse(read('fixtures/url_inputs.json'));
const shown = run('return (i, b) => { try { return parts(b == null ? new URL(i) : new URL(i, b)); } catch { return null; } }', {});
urls.cases = urls.cases.map(c => ({ input: c.input, base: c.base, expected: shown(c.input, c.base) }));
const set = run('return (h, k, v) => { const u = new URL(h); u[k] = v; return parts(u); }', {});
urls.setters = urls.setters.map(c => ({ href: c.href, key: c.key, value: c.value, expected: set(c.href, c.key, c.value) }));
writeFileSync(join(here, 'fixtures/url_inputs.json'), JSON.stringify(urls, null, 0).replaceAll('},{', '},\n{') + '\n');
clearInterval(alive);
