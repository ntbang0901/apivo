import { beforeEach, expect, test, vi } from 'vitest';
import type { ImportDone, ImportPlan } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { addSources, applyImport, begin, end, stopReading, useImport } from './state';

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
      },
      collections: [{ name, clash: null, outline: [], more: 0 }],
      requests: [],
      environments: [],
      globals: [],
      notes: [],
    },
  ],
  ignored: [],
  ignoredCount: 0,
});
const text = (value: string) => [{ type: 'text' as const, text: value }];

beforeEach(end);

test('đọc xong trễ hơn lần dán sau thì bị bỏ', async () => {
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

test('bấm dừng thì phần ruột cũng thôi đọc và kết quả về sau không hiện ra', async () => {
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

test('ghi hỏng thì vẫn ở bước xem trước với đủ lựa chọn', async () => {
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

test('có chỗ cần xem lại thì ở lại để hiện danh sách', async () => {
  const done: ImportDone = {
    items: [],
    globals: 0,
    notes: [{ file: 'a', place: 'Xem', text: 'chưa có', item: null }],
  };
  const apply = vi.fn(() => done);
  fakeEngine({
    'import.formats': () => [],
    'import.read': () => planOf('Đơn'),
    'import.apply': apply,
    'workspace.tree': () => ({ collections: [], environments: [], nodes: {} }),
  });
  begin();
  await addSources(text('một'));
  expect(await applyImport()).toBe(false);
  expect(useImport.getState()).toMatchObject({ page: 'done', finished: { done } });
});
