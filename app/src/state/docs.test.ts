import { expect, test, vi } from 'vitest';
import { EngineError } from '@/engine/client';
import { fakeEngine } from '../../tests/engine';
import { blankEnvironment, blankRequest } from './blank';
import { checkDrafts, docOf, fillDrafts, keepValue, type OpenDoc } from './docs';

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
