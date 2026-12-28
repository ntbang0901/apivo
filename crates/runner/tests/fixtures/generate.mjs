// Runs the collections in cases/ with postman-runtime and writes the results to expected/. cargo test only reads
// expected/ and needs no Node.
//
// Usage: in a temporary directory run `npm install postman-runtime@7.57.0 postman-collection@5.3.1`, then
//   ORACLE=<that directory> node generate.mjs [group names...]
//
// Each file in cases/ exports an array of cases. "__BASE__" anywhere is the address of the server recording
// requests. A case needing random values puts them in the "X-Random" header, the only one not compared, and checks them
// in a script. The keys of a case:
//   name, collection   the collection in v2.1 form
//   environment, globals   an object, or an array of {key, value, type, disabled}
//   data, iterations   data rows and iteration count
//   settings           run-wide settings, keys named as in protocolProfileBehavior
//   stopOnFailure
//   files              {name: content}, placed in the working directory
//   replies            {path: reply, or an array replied in turn}. A reply is
//   {status, reason, headers: [[name, value]], body | bodyBase64, delay, close}.
//   For a path not in the table the server echoes the request as JSON.
//   ours, why          a function turning the reference's result into what s1post deliberately does, and why. The changed part
//   is still kept as is under "postman".
//   newman             why Newman differs from postman-runtime, see cross-newman.mjs
//   warnings           warnings s1post must raise, exact text and order. The reference has none, so without this key
//   they are not compared.
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { run, runAll } from './postman.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const only = process.argv.slice(2);
mkdirSync(join(here, 'expected'), { recursive: true });
for (const file of readdirSync(join(here, 'cases')).sort()) {
  const group = file.replace(/\.mjs$/, '');
  if (only.length && !only.includes(group)) continue;
  const { default: cases } = await import(join(here, 'cases', file));
  const results = await runAll(cases, record);
  const good = results.filter(({ status }) => status === 'fulfilled').map(({ value }) => value);
  writeFileSync(join(here, 'expected', `${group}.json`), `${pretty(good)}\n`);
  console.log(`${group}: ${good.length}`);
  for (const { reason } of results.filter(({ status }) => status === 'rejected')) {
    process.exitCode = 1;
    console.error(`  không ghi được ca ${reason.message}`);
  }
}

async function record({ ours, why, ...test }) {
  const out = await run(test);
  if (!ours) return out;
  if (!why) throw new Error(`${test.name}: có "ours" thì phải có "why"`);
  const expected = structuredClone(out.expected);
  ours(expected);
  const changed = Object.entries(out.expected).filter(([part, value]) => JSON.stringify(value) !== JSON.stringify(expected[part]));
  if (!changed.length) throw new Error(`${test.name}: "ours" không khác gì Postman`);
  return { ...out, expected, why, postman: Object.fromEntries(changed) };
}

/** JSON wrapped when long, so files stay short and changes show in git diff. */
function pretty(value, indent = '') {
  const flat = JSON.stringify(value);
  if (flat.length + indent.length <= 120 || typeof value !== 'object') return flat;
  const inner = `${indent} `;
  const isList = Array.isArray(value);
  const rows = isList ? value.map((item) => pretty(item, inner)) : Object.entries(value).map(([key, item]) => `${JSON.stringify(key)}: ${pretty(item, inner)}`);
  const [open, close] = isList ? '[]' : '{}';
  return `${open}\n${inner}${rows.join(`,\n${inner}`)}\n${indent}${close}`;
}
