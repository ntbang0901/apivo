import { expect, test, vi } from 'vitest';
import { EngineError } from '@/engine/client';
import { fakeEngine } from '../../tests/engine';
import { blankRequest } from './blank';
import { checkDrafts, docOf, fillDrafts, type OpenDoc } from './docs';

const request = (url: string) => ({ kind: 'request' as const, ...blankRequest({ url }) });

/** Bản nháp còn lại từ lần mở app trước, khi file còn ở bản `1`. */
function leftover(id: string, typed: string): OpenDoc {
  const saved = { doc: request('https://a.test/cu'), revision: '1' };
  return { id, doc: request(typed), saved, parent: null, dirty: true, outside: null };
}

/** Những file đang có trên đĩa. */
function onDisk(files: Record<string, { doc: ReturnType<typeof request>; revision: string }>) {
  return fakeEngine({
    'workspace.nodes': () => [],
    'workspace.tree': () => ({ collections: [], environments: [], nodes: {} }),
    'item.read': ({ id }) => {
      const found = files[id];
      if (found) return found as never;
      throw new EngineError({ code: 'notFound', message: 'không còn', detail: null });
    },
  });
}

test('mở lại app thì biết ngay file của bản nháp đã đổi hay đã mất trong lúc app tắt', async () => {
  onDisk({
    giu: { doc: request('https://a.test/cu'), revision: '1' },
    doi: { doc: request('https://a.test/nguoi-khac'), revision: '2' },
  });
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
