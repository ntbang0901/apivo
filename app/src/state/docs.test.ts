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

/** Bản nháp còn lại từ lần mở app trước, khi file còn ở bản `1`. */
function leftover(id: string, typed: string): OpenDoc {
  const saved = { doc: request('https://a.test/cu'), revision: '1' };
  return { id, doc: request(typed), saved, parent: null, dirty: true, outside: null };
}

/** Những file đang có trên đĩa. */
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

test('mở lại app thì biết ngay file của bản nháp đã đổi hay đã mất trong lúc app tắt', async () => {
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

test('file đã có đúng nội dung của bản nháp thì coi như đã lưu', async () => {
  onDisk({ a: { doc: request('https://a.test/moi'), revision: '2' } });
  fillDrafts({ a: leftover('a', 'https://a.test/moi') } as never);
  await checkDrafts();
  expect(docOf('a')).toMatchObject({ dirty: false, outside: null, saved: { revision: '2' } });
});

test('tab không có gì chưa lưu thì theo luôn bản mới trong file', async () => {
  const { emit } = onDisk({ a: { doc: request('https://a.test/moi'), revision: '2' } });
  fillDrafts({ a: { ...leftover('a', 'https://a.test/cu'), dirty: false } } as never);
  emit({ type: 'itemsChanged', added: [], changed: ['a'], removed: [], moved: false });
  await vi.waitFor(() => expect(docOf('a')?.saved?.revision).toBe('2'));
  expect(docOf('a')).toMatchObject({ dirty: false, doc: { url: 'https://a.test/moi' } });
});

test('file bị xóa rồi lấy lại thì tab thôi báo là file đã mất', async () => {
  const { emit } = onDisk({ a: { doc: request('https://a.test/cu'), revision: '1' } });
  fillDrafts({ a: leftover('a', 'x') } as never);
  emit({ type: 'itemsChanged', added: [], changed: [], removed: ['a'], moved: false });
  expect(docOf('a')).toMatchObject({ outside: 'removed', doc: { url: 'x' } });
  emit({ type: 'itemsChanged', added: ['a'], changed: [], removed: [], moved: false });
  await vi.waitFor(() => expect(docOf('a')?.outside).toBeNull());
  expect(docOf('a')).toMatchObject({ dirty: true, doc: { url: 'x' } });
});

test('phần ruột không trả lời được thì không coi là file đã mất', async () => {
  fakeEngine({
    'item.read': () => {
      throw new EngineError({ code: 'internal', message: 'đứt', detail: null });
    },
  });
  fillDrafts({ a: leftover('a', 'x') } as never);
  await checkDrafts();
  expect(docOf('a')).toMatchObject({ outside: null, dirty: true });
});

test('lưu bí mật vào môi trường đang sửa dở thì chữ chưa lưu còn nguyên và không thành xung đột', async () => {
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

/** Như phần ruột thật: từ chối bản ghi dựa trên bản cũ, và câu trả lời tới sau khi việc đã xong. */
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

test('nhiều việc liền nhau trên một mục thì việc nào cũng vào file, không việc nào tưởng file bị sửa từ ngoài', async () => {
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

test('vừa sửa thẳng vào file vừa bấm lưu thì giữ được cả hai', async () => {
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

test('sang workspace khác khi còn việc đợi ghi thì không ghi nhầm vào đó, và nói ra', async () => {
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

test('hai bên sửa hai chỗ thì ghép lại mà không hỏi, và lần lưu sau dựa trên bản mới', async () => {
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

test('đang ghép mà người dùng gõ tiếp thì chữ vừa gõ không mất', async () => {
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

test('lưu gặp file đã đổi ở chỗ khác thì ghép rồi lưu luôn', async () => {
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
  'sang workspace khác giữa lúc đợi %s thì không đụng tới nháp cùng ID ở đó',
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

test('file hỏng dở thì tab báo lỗi, sửa xong thì tab tự hiện lại', async () => {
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
