import { beforeEach, expect, test, vi } from 'vitest';
import type { ImportDone, ImportFile, ImportPlan } from '@/engine/api';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../../tests/engine';
import { opened } from '../../../tests/workspaces';
import {
  addFiles,
  addSources,
  applyImport,
  begin,
  choose,
  end,
  setOption,
  stopReading,
  useImport,
} from './state';

const planOf = (name: string): ImportPlan => ({
  files: [
    {
      id: '0',
      name,
      path: null,
      format: 'postman',
      formatName: 'Postman',
      error: null,
      options: [],
      chosen: {},
      counts: {
        collections: 1,
        folders: 0,
        requests: 0,
        examples: 0,
        environments: 0,
        variables: 0,
        headerPresets: 0,
      },
      collections: [{ name, clash: null, outline: [], more: 0 }],
      update: null,
      requests: [],
      environments: [],
      globals: [],
      notes: [],
      coveredBy: null,
      unlisted: 0,
    },
  ],
  ignored: [],
  ignoredCount: 0,
});
const text = (value: string) => [{ type: 'text' as const, text: value }];

const drop = (...names: string[]) =>
  ({
    items: names.map((name) => ({ kind: 'file', getAsFile: () => new File(['{}'], name) })),
  }) as unknown as DataTransfer;

beforeEach(end);

test('a read finishing after a later paste is dropped', async () => {
  const waiting: ((plan: ImportPlan) => void)[] = [];
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => new Promise((done) => waiting.push(done)),
  });
  begin();
  const first = addSources(text('một'));
  const second = addSources(text('hai'));
  waiting[1]?.(planOf('Hai'));
  waiting[0]?.(planOf('Một'));
  await Promise.all([first, second]);
  expect(useImport.getState().plan?.files[0]?.name).toBe('Hai');
});

test('pressing stop makes the engine stop reading and later results do not appear', async () => {
  let finish = (_: ImportPlan) => {};
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.read': () =>
      new Promise((done) => {
        finish = done;
      }),
  });
  begin();
  const { id } = useImport.getState();
  const reading = addSources(text('một'));
  stopReading();
  finish(planOf('Một'));
  await reading;
  expect(engine.paramsOf('import.close')).toEqual([{ id }]);
  expect(useImport.getState()).toMatchObject({ page: 'input', plan: null, reading: false });
});

test('a failed write stays on the preview step with every choice', async () => {
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => planOf('Đơn'),
    'import.apply': () => Promise.reject(new Error('hết chỗ')),
  });
  begin();
  await addSources(text('một'));
  expect(await applyImport()).toBe(false);
  expect(useImport.getState()).toMatchObject({ page: 'preview', applying: false });
});

test('with things to review it stays to show the list', async () => {
  const done: ImportDone = {
    items: [],
    globals: 0,
    headerPresets: 0,
    notes: [{ file: 'a', place: 'View', text: 'chưa có', item: null, variable: null }],
    unlisted: 0,
  };
  const apply = vi.fn(() => done);
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => planOf('Đơn'),
    'import.apply': apply,
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
  });
  begin();
  await addSources(text('một'));
  expect(await applyImport()).toBe(false);
  expect(useImport.getState()).toMatchObject({ page: 'done', finished: { done } });
});

test('dropping more files while the previous ones are read keeps both', async () => {
  const engine = fakeEngine({ 'import.formats': () => [], 'import.read': () => planOf('Đơn') });
  begin();
  const first = addFiles(drop('một.json'));
  expect(useImport.getState().reading).toBe(true);
  await Promise.all([first, addFiles(drop('hai.json'))]);
  const last = engine.paramsOf('import.read').at(-1);
  const names = last?.sources.map((source) => source.type === 'file' && source.name);
  expect(names?.sort()).toEqual(['hai.json', 'một.json']);
});

test('files still opening when the box closes do not enter the next import', async () => {
  const engine = fakeEngine({ 'import.formats': () => [], 'import.read': () => planOf('Đơn') });
  begin();
  const dropping = addFiles(drop('một.json'));
  end();
  begin();
  await dropping;
  expect(engine.paramsOf('import.read')).toEqual([]);
  expect(useImport.getState().reading).toBe(false);
});

test('adding files keeps old choices, except for files whose content changed', async () => {
  let plan = planOf('Đơn');
  fakeEngine({ 'import.formats': () => [], 'import.read': () => plan });
  begin();
  await addSources(text('một'));
  choose('0', { collections: ['replace'] });
  await addSources(text('hai'));
  expect(useImport.getState().choices['0']?.collections).toEqual(['replace']);
  const [file] = plan.files;
  if (!file) throw new Error('thiếu file');
  plan = { ...plan, files: [{ ...file, collections: [...file.collections, ...file.collections] }] };
  await addSources(text('ba'));
  expect(useImport.getState().choices['0']?.collections).toEqual(['add', 'add']);
});

test('adding a file opens the newly added one', async () => {
  const [one] = planOf('Đơn').files;
  if (!one) throw new Error('thiếu file');
  let files = [one];
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => ({ files, ignored: [], ignoredCount: 0 }),
  });
  begin();
  await addSources(text('một'));
  files = [one, { ...one, id: '1' }];
  await addSources(text('hai'));
  expect(useImport.getState().current).toBe('1');
});

test('changing two reading options in a row applies both', async () => {
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.read': () => planOf('Đơn'),
    'import.options': ({ options }) => ({ ...fileIn(planOf('Đơn')), chosen: options }),
  });
  const fileIn = (plan: ImportPlan | null) => {
    const file = plan?.files[0];
    if (!file) throw new Error('thiếu file');
    return file;
  };
  begin();
  await addSources(text('một'));
  choose('0', { place: 'c', group: 'Riêng' });
  const first = setOption(fileIn(useImport.getState().plan), 'a', true);
  const second = setOption(fileIn(useImport.getState().plan), 'b', true);
  await Promise.all([first, second]);
  expect(fileIn(useImport.getState().plan).chosen).toEqual({ a: true, b: true });
  expect(engine.paramsOf('import.options').at(-1)?.options).toEqual({ a: true, b: true });
  expect(useImport.getState().choices['0']).toMatchObject({ place: 'c', group: 'Riêng' });
});

test('changing how to read keeps the clash treatment unless the contents differ', async () => {
  let names = ['Đơn'];
  let answer = () => {};
  const file = (): ImportFile => {
    const [one] = planOf('Đơn').files;
    const [collection] = one?.collections ?? [];
    if (!one || !collection) throw new Error('thiếu file');
    return { ...one, collections: names.map((name) => ({ ...collection, name })) };
  };
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => ({ files: [file()], ignored: [], ignoredCount: 0 }),
    'import.options': ({ options }) =>
      new Promise((done) => {
        answer = () => done({ ...file(), chosen: options });
      }),
  });
  begin();
  await addSources(text('một'));
  choose('0', { collections: ['replace'] });
  const change = async (option: string) => {
    const [current] = useImport.getState().plan?.files ?? [];
    if (!current) throw new Error('thiếu file');
    const turn = setOption(current, option, true);
    expect(useImport.getState().rereading).toBe('0');
    await vi.waitFor(() => {
      answer();
      expect(useImport.getState().rereading).toBeNull();
    });
    await turn;
  };
  await change('a');
  expect(useImport.getState().choices['0']?.collections).toEqual(['replace']);
  names = ['Đơn', 'Kho'];
  await change('b');
  expect(useImport.getState().choices['0']?.collections).toEqual(['add', 'add']);
});

test('pressing Import twice in a row imports once', async () => {
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.read': () => planOf('Đơn'),
    'import.apply': () => ({ items: [], globals: 0, headerPresets: 0, notes: [], unlisted: 0 }),
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
  });
  begin();
  await addSources(text('một'));
  await Promise.all([applyImport(), applyImport()]);
  expect(engine.paramsOf('import.apply')).toHaveLength(1);
});

test('switching workspaces stops offering the old import for review', () => {
  const done: ImportDone = { items: [], globals: 0, headerPresets: 0, notes: [], unlisted: 0 };
  useImport.setState({ finished: { id: 'a', done } });
  useSession.setState({ workspace: opened('khác') });
  expect(useImport.getState().finished).toBeNull();
  useSession.setState({ workspace: null });
});

test('a folder with both .env and collections opens the collection first', async () => {
  const [api] = planOf('kho/bruno.json').files as [ImportFile];
  const env = { ...api, id: 'env', name: 'kho/.env', format: 'dotenv', collections: [] };
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => ({ ...planOf(''), files: [env, api] }),
  });
  begin();
  await addSources([{ type: 'path', path: '/kho' }]);
  expect(useImport.getState().current).toBe(api.id);
});
