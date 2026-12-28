// Generates random collections, runs them with postman-runtime and records results, to find differences from Postman that
// case writers did not think of.
//
// Usage:
//   ORACLE=<as for generate.mjs> node random.mjs <output dir> <seed> <number of cases>
//   S1POST_CASES=<full path of the output dir> cargo test -p s1post-runner --test postman cases_from -- --ignored
//
// The first command writes <output dir>/random-<seed>.json, shaped like expected/. The same seed gives the same cases; a larger
// count only appends. Each case opens a few ports the machine holds for a while after closing, so run batches of a few hundred
// and not several at once: out of ports, every case fails on connection errors.
//
// Deliberate differences are avoided while generating. So a failing case is an s1post bug,
// or a deliberate difference not yet avoided. Shrink a failing case to the smallest still failing one:
//   ORACLE=<as above> node random/shrink.mjs <output dir>/random-<seed>.json '<case name>' ['<text>']
//
// <text> is a piece that must remain in the difference, so shrinking does not slide to another cause in the same case.
// The printed case can be copied into cases/. While a cause is unfixed, drop it from the tables in random/ to keep looking
// for others.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { runAll } from './postman.mjs';
import { makeCase } from './random/case.mjs';

const [folder, seed, count] = process.argv.slice(2);
if (!folder || !seed || !(count > 0)) throw new Error('cách dùng: node random.mjs <thư mục ra> <hạt giống> <số ca>');
const cases = Array.from({ length: Number(count) }, (_, at) => makeCase(seed, at));
const settled = await runAll(cases);
const results = settled.filter(({ status }) => status === 'fulfilled').map(({ value }) => value);
for (const { reason } of settled.filter(({ status }) => status === 'rejected')) console.error(`  không ghi được ca ${reason.message}`);
mkdirSync(folder, { recursive: true });
writeFileSync(join(folder, `random-${seed}.json`), `[\n${results.map((result) => JSON.stringify(result)).join(',\n')}\n]\n`);
console.log(`${seed}: ${results.length} ca`);
