// Shrinks a failing case. Each step removes part of the case and runs both sides again; a smaller case that still differs
// from the reference in the same place is kept, until nothing more can go. The final case is printed, ready for cases/.
//
//   ORACLE=<as for generate.mjs> node shrink.mjs <file .json> <case name> [text that must remain in the difference]
//
// A case often has several causes. The third argument keeps shrinking from sliding to another one.
// S1POST_TEST is the path of the built test binary; without it cargo is called, which is slower.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { runAll } from '../postman.mjs';

const AT_ONCE = 24;
// Removing these keys makes the case malformed, or lands on a deliberate difference.
const KEPT_KEYS = new Set(['name', 'key', 'value', 'type', 'src', 'mode', 'host', 'raw', 'listen', 'script', 'exec', 'request', 'url', 'item', 'collection']);
// Cutting script text gives syntax errors, and the two sides word those differently anyway.
const KEPT_TEXTS = new Set(['name', 'type', 'mode', 'listen', 'exec', 'method', 'language', 'bodyBase64']);

function* smaller(value, key) {
  if (key === 'headers' && typeof value?.[0] === 'string') {
    // A [name, value] header pair in a reply.
    for (const less of smaller(value[1], 'value')) yield [value[0], less];
  } else if (Array.isArray(value)) {
    for (let size = value.length; size > 0; size >>= 1) {
      for (let at = 0; at < value.length; at += size) yield value.toSpliced(at, size);
    }
    for (const [at, child] of value.entries()) {
      if (Array.isArray(child?.item)) yield value.toSpliced(at, 1, ...child.item);
      for (const less of smaller(child, key)) yield value.with(at, less);
    }
  } else if (value !== null && typeof value === 'object') {
    for (const name of Object.keys(value)) {
      const { [name]: child, ...rest } = value;
      if (!KEPT_KEYS.has(name)) yield rest;
      for (const less of smaller(child, name)) yield { ...value, [name]: less };
    }
  } else if (typeof value === 'string' && !KEPT_TEXTS.has(key)) {
    const parts = value.match(/__BASE__|\{\{[^{}]*\}\}|\w+:\/\/|%[0-9A-F]{2}|[\p{L}\p{N}_]+|[^]/gu) ?? [];
    for (let size = parts.length; size > 0; size >>= 1) {
      for (let at = 0; at < parts.length; at += size) {
        if (!/__BASE__|\{\{base\}\}/.test(parts.slice(at, at + size))) yield parts.toSpliced(at, size).join('');
      }
    }
  }
}

/** The differences of each case: [{path, text}]. */
async function differences(cases) {
  const folder = mkdtempSync(join(tmpdir(), 'shrink-'));
  const file = join(folder, 'cases.json');
  // A removal that crashes the reference cannot be compared, so it is not kept.
  const settled = await runAll(cases.map((test, at) => ({ ...test, name: String(at) })));
  const results = settled.filter(({ status }) => status === 'fulfilled').map(({ value }) => value);
  if (!results.length) return cases.map(() => []);
  writeFileSync(file, JSON.stringify(results));
  const built = process.env.S1POST_TEST;
  const [command, ...args] = built ? [built, 'cases_from', '--ignored'] : ['cargo', 'test', '-p', 's1post-runner', '--test', 'postman', 'cases_from', '--', '--ignored'];
  const { stdout } = spawnSync(command, args, { env: { ...process.env, S1POST_CASES: file }, maxBuffer: 2 ** 30, encoding: 'utf8' });
  rmSync(folder, { recursive: true });
  if (!/^test result: ok|differences from Postman/m.test(stdout)) {
    // One case crashing the comparison loses the results of the whole batch, so find which one.
    if (cases.length === 1) return [[{ path: 'sập', text: stdout }]];
    const alone = [];
    for (const test of cases) alone.push(...(await differences([test])));
    return alone;
  }
  const found = cases.map(() => []);
  for (const [, at, path, postman, ours] of stdout.matchAll(/^"(\d+)": (\S+)\n  Postman: (.*)\n  ta: {6}(.*)$/gm)) {
    found[at].push({ path: path.replace(/\d+/g, ''), text: `${path}\n  Postman: ${postman}\n  ta:      ${ours}` });
  }
  return found;
}

const [file, name, wanted = ''] = process.argv.slice(2);
const chosen = JSON.parse(readFileSync(file, 'utf8')).find((test) => test.name === name);
if (!chosen) throw new Error(`không có ca "${name}" trong ${file}`);
const { expected, why, postman, warnings, ...input } = chosen;
const [first] = await differences([input]);
const target = first.find(({ text }) => text.includes(wanted));
if (!target) throw new Error('ca này không khác Postman ở chỗ cần tìm');
// s1post refuses to run a collection with no request left, and an empty reply list leaves the server nothing to answer.
const canRun = ({ collection, replies = {} }) => JSON.stringify(collection).includes('"request":') && !Object.values(replies).some((list) => list.length === 0);
const isRed = (found) => found.some(({ path, text }) => path === target.path && text.includes(wanted));

let best = input;
for (let from = 0, improved = false; ; ) {
  const tries = [...smaller(best)].filter(canRun);
  if (from >= tries.length) {
    if (!improved) break;
    [from, improved] = [0, false];
    continue;
  }
  const batch = tries.slice(from, from + AT_ONCE);
  const red = (await differences(batch)).findIndex(isRed);
  // The removals before this one are already tried, so continue from here and start over only at the end.
  from += red < 0 ? batch.length : red;
  if (red >= 0) [best, improved] = [batch[red], true];
}
const [last] = await differences([best]);
console.log(JSON.stringify(best, null, 1));
console.log(last.map(({ text }) => text).join('\n'));
