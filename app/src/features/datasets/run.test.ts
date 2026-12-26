import { afterEach, beforeEach, expect, test } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { saveBeforeLeaving } from '@/state/leaving';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { runQuery } from './run';
import { rowsOf, useDatasets } from './state';

const original = { ...platform };
let close: () => Promise<void>;

beforeEach(() => {
  useDatasets.setState({ runs: {} });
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

/** Mỗi lần hỏi đợi tới khi test cho trả lời. */
function slowEngine() {
  const waiting: ((result: string) => void)[] = [];
  const engine = fakeEngine({
    'dataset.query': () =>
      new Promise((resolve) =>
        waiting.push((result) =>
          resolve({ result, columns: [], rows: 1, done: true, page: [], elapsedMs: 1 }),
        ),
      ),
  });
  const closed = () => engine.paramsOf('dataset.close').map(({ result }) => result);
  return { engine, waiting, closed };
}

const shown = () => {
  const run = useDatasets.getState().runs['d1/s1'];
  return run && rowsOf(run)?.result;
};

test('chạy lại thì bảng cũ còn đó cho tới khi có bảng mới', async () => {
  const { waiting, closed } = slowEngine();
  const first = runQuery('d1', 'd1/s1', { view: 's1' });
  waiting[0]?.('cũ');
  await first;

  void runQuery('d1', 'd1/s1', { view: 's1' });
  const last = runQuery('d1', 'd1/s1', { view: 's1' });
  expect(shown()).toBe('cũ');
  waiting[1]?.('giữa');
  waiting[2]?.('mới');
  await last;

  expect(shown()).toBe('mới');
  expect(closed().toSorted()).toEqual(['cũ', 'giữa']);
});

test('sang workspace khác thì câu đang chạy bị dừng và kết quả được bỏ', async () => {
  const { engine, waiting, closed } = slowEngine();
  moveTo('a');
  const first = runQuery('d1', 'd1/s1', { view: 's1' });
  waiting[0]?.('r1');
  await first;
  void runQuery('d1', 'd1/s1', { view: 's1' });

  moveTo('b');

  expect(engine.paramsOf('dataset.cancel')).toHaveLength(1);
  expect(closed()).toEqual(['r1']);
  expect(shown()).toBeUndefined();
});
