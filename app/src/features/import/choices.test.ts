import { expect, test } from 'vitest';
import type { ImportFile } from '@/engine/api';
import {
  blockedBy,
  choiceAfter,
  choiceFor,
  describeDone,
  settleClashes,
  toApply,
  totalsOf,
  updatesOf,
} from './choices';

const file = (some: Partial<ImportFile>): ImportFile => ({
  id: '0',
  name: 'a.json',
  path: null,
  format: 'postman',
  formatName: 'Postman',
  error: null,
  options: [],
  chosen: {},
  counts: {
    collections: 0,
    folders: 0,
    requests: 0,
    examples: 0,
    environments: 0,
    variables: 0,
    headerPresets: 0,
  },
  collections: [],
  update: null,
  requests: [],
  environments: [],
  globals: [],
  notes: [],
  coveredBy: null,
  unlisted: 0,
  ...some,
});

const found = (name: string, clash: string | null) => ({
  name,
  clash: clash ? { id: clash, name } : null,
  outline: [],
  more: 0,
});

const dotenv = file({
  id: 'env',
  format: 'dotenv',
  environments: [
    { name: 'thử', clash: null, variables: [{ name: 'KHOA', value: '1', secret: true }] },
  ],
});

test('preselects importing everything without touching what exists', () => {
  const both = file({ collections: [found('A', 'a'), found('B', null)] });
  const choice = choiceFor(both, null);
  expect(choice).toMatchObject({ on: true, collections: ['add', 'add'], globals: 'skip' });
  expect(choiceFor(file({ error: { message: 'hỏng', line: 1, column: 1 } }), null).on).toBe(false);
});

test('a linked specification read again is compared, each file with its own collection', () => {
  const spec = (id: string, linked = true) =>
    file({
      id,
      format: 'openapi',
      collections: [found(id, id)],
      update: { collection: `c-${id}`, source: `/${id}.yaml`, linked },
    });
  const files = [spec('a'), spec('b'), spec('made before', false)];
  const choices = Object.fromEntries(files.map((one) => [one.id, choiceFor(one, null)]));
  expect(updatesOf(files, choices)).toEqual([
    { collection: 'c-a', source: '/a.yaml' },
    { collection: 'c-b', source: '/b.yaml' },
  ]);
  expect(totalsOf(files, choices).collections).toBe(1);
  expect(toApply(files, choices).map((one) => one.collections)).toEqual([
    ['skip'],
    ['skip'],
    ['add'],
  ]);

  const [first] = files;
  const choice = choices.a;
  if (!first || !choice) throw new Error('no file');
  const replaced = settleClashes(first, choice, 'replace');
  expect(updatesOf(files, { a: replaced })).toEqual([]);
  // Reading it again with another option keeps what was answered.
  expect(updatesOf(files, { a: choiceAfter(first, first, replaced) })).toEqual([]);
  expect(updatesOf(files, { a: { ...choice, collections: ['skip'] } })).toEqual([]);
});

test('a .env file already wholly inside a collection is not preselected', () => {
  expect(choiceFor({ ...dotenv, coveredBy: 'Kho' }, null).on).toBe(false);
  expect(choiceFor(dotenv, null).on).toBe(true);
});

test('replace all only applies to clashes the user has not removed', () => {
  const many = file({ collections: [found('A', 'a'), found('B', null), found('C', 'c')] });
  const choice = { ...choiceFor(many, null), collections: ['add', 'add', 'skip'] as const };
  const settled = settleClashes(
    many,
    { ...choice, collections: [...choice.collections] },
    'replace',
  );
  expect(settled.collections).toEqual(['replace', 'add', 'skip']);
});

test('the count on the button leaves out removed files and existing global variables', () => {
  const globals = file({
    id: 'g',
    globals: [
      { name: 'a', exists: true },
      { name: 'b', exists: false },
    ],
  });
  const files = [dotenv, globals];
  const choices = { env: choiceFor(dotenv, null), g: choiceFor(globals, null) };
  expect(totalsOf(files, choices)).toMatchObject({ environments: 1, globals: 1 });
  choices.env.on = false;
  choices.g.globals = 'overwrite';
  expect(totalsOf(files, choices)).toMatchObject({ environments: 0, globals: 2 });
});

test('missing an environment name or new collection name blocks importing', () => {
  const loose = file({
    id: 'r',
    requests: [{ kind: 'request', name: 'View', method: 'GET', children: [] }],
  });
  const choices = { env: choiceFor(dotenv, null), r: choiceFor(loose, null) };
  expect(blockedBy([dotenv, loose], choices)).toBeNull();
  choices.r.group = ' ';
  expect(blockedBy([dotenv, loose], choices)).toBe('The new collection needs a name');
  choices.r.place = 'folder';
  expect(blockedBy([dotenv, loose], choices)).toBeNull();
  if (choices.env.dotenv) choices.env.dotenv.name = '';
  expect(blockedBy([dotenv, loose], choices)).toBe('The new environment needs a name');
});

test('sending leaves out unchosen files and unnamed variable rows', () => {
  const choices = {
    env: choiceFor(dotenv, null),
    '0': { ...choiceFor(file({}), null), on: false },
  };
  choices.env.dotenv?.variables.push({ name: ' ', value: 'x', secret: false });
  const sent = toApply([file({}), dotenv], choices);
  expect(sent).toHaveLength(1);
  expect(sent[0]).not.toHaveProperty('place');
  expect(sent[0]?.dotenv?.variables).toEqual([{ name: 'KHOA', value: '1', secret: true }]);
});

test('importing one thing names it in the message', () => {
  const item = (name: string) => ({ id: name, kind: 'collection' as const, name });
  expect(
    describeDone({ items: [item('Đơn 😀')], globals: 0, headerPresets: 0, notes: [], unlisted: 0 }),
  ).toBe('“Đơn 😀”');
  expect(
    describeDone({
      items: [item('A'), item('B')],
      globals: 1,
      headerPresets: 0,
      notes: [],
      unlisted: 0,
    }),
  ).toBe('2 collections, 1 global');
});

test('the message counts WebSockets with requests', () => {
  const items = (['websocket', 'request', 'websocket'] as const).map((kind, at) => ({
    id: `${at}`,
    kind,
    name: `${at}`,
  }));
  expect(describeDone({ items, globals: 0, headerPresets: 0, notes: [], unlisted: 0 })).toBe(
    '3 requests',
  );
});
