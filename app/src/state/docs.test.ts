import { expect, test, vi } from 'vitest';
import type { Reconciled } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { fakeEngine } from '../../tests/engine';
import { blankRequest } from './blank';
import { checkDrafts, docOf, editDoc, fillDrafts, type OpenDoc, saveDoc, useDocs } from './docs';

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
