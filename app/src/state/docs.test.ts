import { expect, test, vi } from 'vitest';
import type { EnvironmentDoc, Reconciled } from '@/engine/api';
import { EngineError, enterWorkspace } from '@/engine/client';
import { fakeEngine } from '../../tests/engine';
import { blankEnvironment, blankRequest } from './blank';
import {
  amendItem,
  checkDrafts,
  docOf,
  editDoc,
  fillDrafts,
  keepValue,
  type OpenDoc,
  renameItem,
  saveDoc,
  useDocs,
} from './docs';

const request = (url: string) => ({ kind: 'request' as const, ...blankRequest({ url }) });

/** A draft left from the previous run, when the file was at version `1`. */
function leftover(id: string, typed: string): OpenDoc {
  const saved = { doc: request('https://a.test/cu'), revision: '1' };
  return { id, doc: request(typed), saved, parent: null, dirty: true, outside: null };
}

/** The files now on disk. */
function onDisk(
  files: Record<string, { doc: ReturnType<typeof request>; revision: string }>,
  joined: Partial<Reconciled> = {},
) {
  return fakeEngine({
    'workspace.nodes': () => [],
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
    'item.read': ({ id }) => {
      const found = files[id];
      if (found) return found as never;
      throw new EngineError({ code: 'notFound', message: 'không còn', detail: null });
    },
    'item.reconcile': ({ id, mine }) => {
      const { doc, revision } = files[id] as (typeof files)[string];
      return { doc: mine, theirs: doc, revision, conflicts: [], ...joined };
    },
  });
}

test("reopening the app knows at once that a draft's file changed or vanished while it was closed", async () => {
  const files = {
    giu: { doc: request('https://a.test/cu'), revision: '1' },
    doi: { doc: request('https://a.test/nguoi-khac'), revision: '2' },
  };
  onDisk(files, { conflicts: ['url'] });
  const drafts = [leftover('giu', 'x'), leftover('doi', 'x'), leftover('mat', 'x')];
  fillDrafts(Object.fromEntries(drafts.map((draft) => [draft.id, draft])) as never);
  await checkDrafts();
  expect(docOf('giu')?.outside).toBeNull();
  expect(docOf('doi')).toMatchObject({ outside: 'changed', doc: { url: 'x' } });
  expect(docOf('mat')).toMatchObject({ outside: 'removed', doc: { url: 'x' } });
});

test("a file already holding the draft's content counts as saved", async () => {
  onDisk({ a: { doc: request('https://a.test/moi'), revision: '2' } });
  fillDrafts({ a: leftover('a', 'https://a.test/moi') } as never);
  await checkDrafts();
  expect(docOf('a')).toMatchObject({ dirty: false, outside: null, saved: { revision: '2' } });
});

test("a tab with nothing unsaved follows the file's new version", async () => {
  const { emit } = onDisk({ a: { doc: request('https://a.test/moi'), revision: '2' } });
  fillDrafts({ a: { ...leftover('a', 'https://a.test/cu'), dirty: false } } as never);
  emit({ type: 'itemsChanged', added: [], changed: ['a'], removed: [], moved: false });
  await vi.waitFor(() => expect(docOf('a')?.saved?.revision).toBe('2'));
  expect(docOf('a')).toMatchObject({ dirty: false, doc: { url: 'https://a.test/moi' } });
});

test('a file deleted then restored clears the lost-file notice', async () => {
  const { emit } = onDisk({ a: { doc: request('https://a.test/cu'), revision: '1' } });
  fillDrafts({ a: leftover('a', 'x') } as never);
  emit({ type: 'itemsChanged', added: [], changed: [], removed: ['a'], moved: false });
  expect(docOf('a')).toMatchObject({ outside: 'removed', doc: { url: 'x' } });
  emit({ type: 'itemsChanged', added: ['a'], changed: [], removed: [], moved: false });
  await vi.waitFor(() => expect(docOf('a')?.outside).toBeNull());
  expect(docOf('a')).toMatchObject({ dirty: true, doc: { url: 'x' } });
});

test('an engine that cannot answer does not mean the file is lost', async () => {
  fakeEngine({
    'item.read': () => {
      throw new EngineError({ code: 'internal', message: 'đứt', detail: null });
    },
  });
  fillDrafts({ a: leftover('a', 'x') } as never);
  await checkDrafts();
  expect(docOf('a')).toMatchObject({ outside: null, dirty: true });
});

test('saving a secret into a half-edited environment keeps unsaved text and raises no conflict', async () => {
  const variable = (name: string, secret = false) => ({
    name,
    value: secret ? null : 'x',
    description: '',
    secret,
    enabled: true,
  });
  const doc = (...variables: ReturnType<typeof variable>[]) => ({
    kind: 'environment' as const,
    ...blankEnvironment('Thật'),
    variables,
  });
  const { paramsOf } = fakeEngine({
    'variables.keep': () => null,
    'item.read': () =>
      ({ doc: doc(variable('cu'), variable('khoa', true)), revision: '2' }) as never,
  });
  const saved = { doc: doc(variable('cu')), revision: '1' };
  const typing = doc(variable('cu'), variable('dang-go'));
  fillDrafts({
    a: { id: 'a', doc: typing, saved, parent: null, dirty: true, outside: null },
  } as never);
  const value = { scope: 'a', name: 'khoa', value: 'rat-kin', secret: true };
  await keepValue(value);
  expect(paramsOf('variables.keep')).toEqual([value]);
  expect(docOf('a')).toMatchObject({ dirty: true, outside: null, saved: { revision: '2' } });
  const names = (docOf('a')?.doc as typeof typing | undefined)?.variables.map(({ name }) => name);
  expect(names).toEqual(['cu', 'dang-go', 'khoa']);
  expect(JSON.stringify(docOf('a'))).not.toContain('rat-kin');
});

/** Like the real engine: rejects writes based on an old version, and answers after the work is done. */
function environmentOnDisk() {
  const disk = {
    doc: { kind: 'environment' as const, ...blankEnvironment('Thật') },
    revision: '1',
  };
  const put = (change: Partial<EnvironmentDoc>) => {
    disk.doc = { ...disk.doc, ...change };
    disk.revision = String(Number(disk.revision) + 1);
    return arriving({ revision: disk.revision });
  };
  const arriving = <T>(answer: T) => new Promise<T>((resolve) => setTimeout(resolve, 1, answer));
  const reading = Promise.withResolvers<void>();
  fakeEngine({
    'item.read': () => {
      reading.resolve();
      return arriving({ ...disk }) as never;
    },
    'item.save': ({ doc, revision }) => {
      if (revision !== disk.revision) {
        throw new EngineError({ code: 'conflict', message: 'file đã đổi', detail: null });
      }
      return put(doc as EnvironmentDoc);
    },
    'item.rename': ({ name }) => put({ name }),
    'variables.keep': ({ name, secret }) => {
      const row = { name, value: null, description: '', secret, enabled: true };
      return put({ variables: [...disk.doc.variables, row] }).then(() => null);
    },
  });
  return { disk, reading: reading.promise };
}

test('several actions in a row on one item all reach the file, none mistaking it for an outside change', async () => {
  const { disk, reading } = environmentOnDisk();
  const described = (more: string) =>
    amendItem<'environment'>('a', (doc) => ({ ...doc, description: `${doc.description}${more}` }));
  const first = described('một');
  await reading;
  await Promise.all([
    first,
    keepValue({ scope: 'a', name: 'khoa', value: 'rat-kin', secret: true }),
    described(' hai'),
    renameItem('a', 'Mới'),
    described(' ba'),
  ]);
  expect(disk.doc).toMatchObject({
    name: 'Mới',
    description: 'một hai ba',
    variables: [{ name: 'khoa' }],
  });
});

test('editing the file directly while pressing save keeps both', async () => {
  const { disk, reading } = environmentOnDisk();
  const open = { id: 'a', saved: { ...disk }, parent: null, dirty: true, outside: null };
  fillDrafts({ a: { ...open, doc: { ...disk.doc, extends: 'chung' } } } as never);
  const amended = amendItem<'environment'>('a', (doc) => ({ ...doc, description: 'thật' }));
  await reading;
  expect(await saveDoc('a')).toBe('saved');
  await amended;
  expect(disk.doc).toMatchObject({ description: 'thật', extends: 'chung' });
  expect(docOf('a')).toMatchObject({ dirty: false, saved: { revision: disk.revision } });
});

test('switching workspaces with writes pending does not write into the new one, and says so', async () => {
  const { disk, reading } = environmentOnDisk();
  const first = amendItem<'environment'>('a', (doc) => ({ ...doc, description: 'thật' }));
  const second = renameItem('a', 'Mới');
  await reading;
  enterWorkspace('khác');
  const results = await Promise.allSettled([first, second]);
  enterWorkspace(null);
  const reason = new Error('You switched to another workspace before the app could save');
  expect(results).toEqual([
    { status: 'rejected', reason },
    { status: 'rejected', reason },
  ]);
  expect(disk.revision).toBe('1');
});

test('both sides editing different places merge without asking, and the next save builds on the new version', async () => {
  const doc = { ...request('https://a.test/cu'), method: 'POST' };
  const joined = { ...request('x'), method: 'POST' };
  const { emit, paramsOf } = onDisk({ a: { doc, revision: '2' } }, { doc: joined });
  fillDrafts({ a: leftover('a', 'x') } as never);
  emit({ type: 'itemsChanged', added: [], changed: ['a'], removed: [], moved: false });
  await vi.waitFor(() => expect(docOf('a')?.saved?.revision).toBe('2'));
  expect(docOf('a')).toMatchObject({ outside: null, dirty: true, doc: joined });
  expect(paramsOf('item.reconcile')).toMatchObject([
    { base: { url: 'https://a.test/cu' }, mine: { url: 'x' } },
  ]);
});

test('typing during a merge is not lost', async () => {
  let asked = 0;
  fakeEngine({
    'item.read': () => ({ doc: request('khac'), revision: '2' }) as never,
    'item.reconcile': ({ id, mine }) => {
      if (!asked++) editDoc<'request'>(id, { method: 'PUT' });
      return { doc: mine, theirs: request('khac'), revision: '2', conflicts: [] };
    },
  });
  fillDrafts({ a: leftover('a', 'x') } as never);
  await checkDrafts();
  expect(asked).toBe(2);
  expect(docOf('a')).toMatchObject({ outside: null, doc: { url: 'x', method: 'PUT' } });
});

test('saving onto a file changed elsewhere merges then saves', async () => {
  const saves: (string | null | undefined)[] = [];
  fakeEngine({
    'item.save': ({ revision }) => {
      saves.push(revision);
      if (revision === '2') return { revision: '3' };
      throw new EngineError({ code: 'conflict', message: 'đã đổi', detail: null });
    },
    'item.reconcile': ({ mine }) => ({
      doc: mine,
      theirs: request('khac'),
      revision: '2',
      conflicts: [],
    }),
  });
  fillDrafts({ a: leftover('a', 'x') } as never);
  expect(await saveDoc('a')).toBe('saved');
  expect(saves).toEqual(['1', '2']);
  expect(docOf('a')).toMatchObject({ dirty: false, saved: { revision: '3' } });
});

test.each(['item.save', 'item.reconcile'])(
  'switching workspaces while awaiting %s does not touch the same-ID draft there',
  async (slow) => {
    let hasLeft = false;
    const leave = (method: string) => {
      if (method !== slow || hasLeft) return;
      hasLeft = true;
      enterWorkspace('hai');
      fillDrafts({ a: leftover('a', 'cua-hai') } as never);
    };
    enterWorkspace('mot');
    const { calls } = fakeEngine({
      'item.save': ({ revision }) => {
        leave('item.save');
        if (revision === '2') return { revision: '3' };
        throw new EngineError({ code: 'conflict', message: 'đã đổi', detail: null });
      },
      'item.reconcile': ({ mine }) => {
        leave('item.reconcile');
        return { doc: mine, theirs: request('khac'), revision: '2', conflicts: [] };
      },
    });
    fillDrafts({ a: leftover('a', 'x') } as never);
    expect(await saveDoc('a')).toBe('left');
    const there = calls.filter(({ workspace }) => workspace === 'hai').map(({ method }) => method);
    expect(there).toEqual([]);
    expect(docOf('a')).toMatchObject({ doc: { url: 'cua-hai' }, saved: { revision: '1' } });
    enterWorkspace(null);
  },
);

test('a half-broken file shows an error in the tab, which returns by itself once fixed', async () => {
  let broken = true;
  const { emit } = fakeEngine({
    'workspace.nodes': () => [],
    'item.read': () => {
      if (!broken) return { doc: request('https://a.test/cu'), revision: '1' } as never;
      throw new EngineError({ code: 'refused', message: 'hỏng ở dòng 2', detail: null });
    },
  });
  fillDrafts({ a: { ...leftover('a', 'https://a.test/cu'), dirty: false } } as never);
  const changed = { type: 'itemsChanged', added: [], changed: ['a'], removed: [], moved: false };
  emit(changed as never);
  await vi.waitFor(() => expect(useDocs.getState().problems.a).toBe('Hỏng ở dòng 2'));
  broken = false;
  emit(changed as never);
  await vi.waitFor(() => expect(useDocs.getState().problems.a).toBeUndefined());
});
