import { beforeEach, expect, test, vi } from 'vitest';
import type { JsonValue } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { startAutosave } from './autosave';
import { blankRequest } from './blank';
import { docOf, editDoc, fillDrafts, type OpenDoc } from './docs';
import { writeNow } from './later';
import { WINDOW } from './own';
import { useSettings } from './settings';
import './windows';

const doc = (url: string) => ({ kind: 'request' as const, ...blankRequest({ url }) });
const saved = { doc: doc('trong-file'), revision: '1' };

const open = (id: string, url: string, change: Partial<OpenDoc> = {}): OpenDoc => ({
  id,
  doc: doc(url),
  saved,
  parent: null,
  dirty: true,
  outside: null,
  ...change,
});

/** Kho nháp mà mọi cửa sổ dùng chung. */
function engineWith(drafts: Record<string, OpenDoc>) {
  return fakeEngine({
    'draft.read': ({ id }) => (drafts[id] ?? null) as unknown as JsonValue,
    'item.read': ({ id }) => ({ id, ...saved }) as never,
    'item.save': () => ({ revision: '2' }),
  });
}

const urlOf = (id: string) => (docOf(id)?.doc as { url: string } | undefined)?.url;
const fill = (...list: OpenDoc[]) =>
  fillDrafts(Object.fromEntries(list.map((one) => [one.id, one])) as never);

beforeEach(async () => {
  await writeNow();
  fill();
});

test('chữ gõ ở cửa sổ khác hiện ra ở đây, còn tin do chính mình gây ra thì bỏ qua', async () => {
  const drafts = { a: open('a', 'cua-so-kia') };
  const engine = engineWith(drafts);
  fill(open('a', 'cu'));
  engine.emit({ type: 'draftChanged', id: 'a', window: WINDOW });
  expect(engine.paramsOf('draft.read')).toEqual([]);
  engine.emit({ type: 'draftChanged', id: 'a', window: 'khac' });
  await vi.waitFor(() => expect(urlOf('a')).toBe('cua-so-kia'));
});

test('đang gõ dở ở đây thì chữ của cửa sổ khác không đè lên', async () => {
  const engine = engineWith({ a: open('a', 'cua-so-kia') });
  fill(open('a', 'cu'));
  editDoc<'request'>('a', { url: 'dang-go' });
  engine.emit({ type: 'draftChanged', id: 'a', window: 'khac' });
  await writeNow();
  expect(urlOf('a')).toBe('dang-go');
  expect(engine.paramsOf('draft.save')).toMatchObject([
    { id: 'a', draft: { doc: { url: 'dang-go' } } },
  ]);
});

test('cửa sổ khác bỏ thay đổi thì ở đây về lại bản trong file, không báo nhầm là còn chưa lưu', async () => {
  const engine = engineWith({});
  fill(open('a', 'cua-so-kia'));
  engine.emit({ type: 'draftChanged', id: 'a', window: 'khac' });
  await vi.waitFor(() => expect(docOf('a')).toMatchObject({ dirty: false }));
  expect(urlOf('a')).toBe('trong-file');
});

test('chữ gõ ở đây còn nguyên khi cửa sổ khác bỏ nháp của nó', async () => {
  const engine = engineWith({});
  fill(open('a', 'cu'));
  editDoc<'request'>('a', { url: 'go-o-day' });
  await writeNow();
  engine.calls.length = 0;
  engine.emit({ type: 'draftChanged', id: 'a', window: 'khac' });
  await vi.waitFor(async () => {
    await writeNow();
    expect(engine.paramsOf('draft.save')).toHaveLength(1);
  });
  expect(urlOf('a')).toBe('go-o-day');
});

test('request chưa lưu bị bỏ ở cửa sổ khác thì ở đây cũng bỏ, không tự ghi lại', async () => {
  const engine = engineWith({});
  fill(open('moi', 'x', { saved: null }));
  engine.emit({ type: 'draftChanged', id: 'moi', window: 'khac' });
  await vi.waitFor(() => expect(docOf('moi')).toBeUndefined());
  expect(engine.paramsOf('draft.save')).toEqual([]);
});

test('chỉ cửa sổ đang gõ mới tự lưu, để hai cửa sổ không tranh nhau ghi file', async () => {
  vi.useFakeTimers();
  try {
    const engine = engineWith({ a: open('a', 'cua-so-kia') });
    useSettings.setState({ autoSave: true });
    const stop = startAutosave();
    engine.emit({ type: 'draftChanged', id: 'a', window: 'khac' });
    await vi.advanceTimersByTimeAsync(3000);
    expect(urlOf('a')).toBe('cua-so-kia');
    expect(engine.paramsOf('item.save')).toEqual([]);
    stop();
  } finally {
    vi.useRealTimers();
    useSettings.setState({ autoSave: false });
  }
});
