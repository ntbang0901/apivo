import { afterEach, beforeEach, expect, test } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { saveBeforeLeaving } from '@/state/leaving';
import { fakeEngine } from '../../../tests/engine';
import { runQuery } from './run';

const original = { ...platform };
let close: () => Promise<void>;

beforeEach(() => {
  adoptPlatform({
    ...original,
    onClosing: (save) => {
      close = save;
    },
  });
});
afterEach(() => adoptPlatform(original));

test('tắt app thì kết quả đã chạy được bỏ, không nằm lại trên đĩa', async () => {
  const engine = fakeEngine({
    'dataset.query': () => ({
      result: 'r1',
      columns: [],
      rows: 0,
      done: true,
      page: [],
      elapsedMs: 1,
    }),
  });
  saveBeforeLeaving();
  await runQuery('d1', 'd1/s1', { view: 's1' });

  await close();

  expect(engine.paramsOf('dataset.close')).toEqual([{ result: 'r1' }]);
});
