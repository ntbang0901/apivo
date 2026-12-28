// Assembles the parts into a whole case, shaped like the ones in cases/.
import { chooser } from './choose.mjs';
import { FILES, auth, request, runSettings, settings } from './request.mjs';
import { isRedirect, reply } from './reply.mjs';
import { script } from './script.mjs';
import { row, variables } from './values.mjs';

const ODD_NAMES = ['Đăng nhập', 'a/b', 'A', ' có cách ', '{{w1}}'];

// The server address only exists in full, so a URL without a scheme or with a separate port needs a script to split it.
const SPLIT =
  "pm.variables.set('bare', pm.variables.get('base').slice(7)); pm.variables.set('port', pm.variables.get('base').split(':')[2]);";
const SPLIT_BASES = [
  '{{bare}}', 'http://{{bare}}', 'HTTP://{{bare}}', 'http://localhost:{{port}}', 'http://u:p%40@{{bare}}',
  'http://{{w1}}:{{w2}}@{{bare}}', 'http://chi_ten@{{bare}}',
];

export function makeCase(seed, at) {
  const r = chooser(`${seed}/${at}`);
  const count = 1 + r.below(5);
  const kept = r.pick(['environment', 'globals', 'collectionVariables']);
  const split = r.chance(0.3);
  const plainUrls = r.chance(0.15);
  const paths = r.list(1, 3, (index) => `/r${index}`);
  const answer = () => reply(r, { paths, plainUrls });
  const replies = Object.fromEntries(paths.map((path) => [path, r.chance(0.2) ? r.list(2, 2, answer) : answer()]));
  const world = {
    kept,
    split,
    paths,
    moved: paths.filter((path) => [replies[path]].flat().some(isRedirect)),
    plainUrls,
    typeOff: r.chance(0.2),
    bases: ['{{base}}', '__BASE__', '{{root}}', ...(split ? SPLIT_BASES : [])],
  };
  const names = r.list(count, count, (index) => (r.chance(0.1) ? r.pick(ODD_NAMES) : 'ABCDE'[index]));
  // A name shared with an earlier request lets setNextRequest jump backwards and loop forever.
  const later = (index) => names.slice(index + 1).filter((name) => !names.slice(0, index + 1).includes(name));
  const items = names.map((name, index) => item(r, world, { name, next: later(index).flatMap((it) => [it, `id-${it}`]) }));
  const base = [{ key: 'base', value: '__BASE__' }, { key: 'root', value: '{{base}}/v1' }];
  const scope = (name, most) => [...(name === kept ? base : []), ...variables(r, most)];
  const events = [...(split ? [{ listen: 'prerequest', script: { exec: [SPLIT] } }] : []), ...level(r, world).event];

  const made = {
    name: `${seed}/${at}`,
    environment: scope('environment', 5),
    globals: scope('globals', 3),
    ...r.maybe(0.25, () => ({ data: r.list(1, 3, () => row(r)) })),
    ...r.maybe(0.2, () => ({ iterations: 1 + r.below(3) })),
    ...r.maybe(0.04, () => ({ stopOnFailure: true })),
    ...r.maybe(0.05, () => ({ settings: runSettings(r) })),
    collection: { info: { name: 'Bộ' }, ...level(r, world), variable: scope('collectionVariables', 4), event: events, item: nest(r, world, items, 0) },
    replies,
  };
  return /src/.test(JSON.stringify(made)) ? { ...made, files: FILES } : made;
}

function item(r, world, { name, next }) {
  const fixed = r.maybe(0.45, () => r.pick(world.paths));
  const own = fixed !== undefined && !world.moved.includes(fixed);
  const scripts = (listen) => r.list(1, r.chance(0.15) ? 2 : 1, () => script(r, world, { listen, own, fixed, next }));
  const event = ['prerequest', 'test'].flatMap((listen) => (r.chance(0.6) ? scripts(listen) : []));
  return {
    name,
    ...r.maybe(0.3, () => ({ id: `id-${name}` })),
    event,
    request: request(r, world, fixed),
    ...r.maybe(0.25, () => ({ protocolProfileBehavior: settings(r, world) })),
  };
}

/** What a collection or folder passes down to the requests inside it. */
function level(r, world) {
  return {
    event: ['prerequest', 'test'].flatMap((listen) => (r.chance(0.2) ? [script(r, world, { listen, own: false })] : [])),
    ...r.maybe(0.15, () => ({ auth: auth(r) })),
    ...r.maybe(0.1, () => ({ protocolProfileBehavior: settings(r, world) })),
    // The reference has no folder variables; nothing can read one declared there.
    ...r.maybe(0.05, () => ({ variable: variables(r, 2) })),
  };
}

/** Groups neighbouring requests into folders, so the run order stays the original one. */
function nest(r, world, items, depth) {
  const out = [];
  for (let at = 0; at < items.length; ) {
    if (depth === 3 || !r.chance(0.3)) {
      out.push(items[at]);
      at += 1;
      continue;
    }
    const size = r.below(items.length - at + 1);
    out.push({ name: `Folder ${depth}${at}`, ...level(r, world), item: nest(r, world, items.slice(at, at + size), depth + 1) });
    at += size;
  }
  return out;
}
