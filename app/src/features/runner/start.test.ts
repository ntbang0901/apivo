import { expect, test, vi } from 'vitest';
import type { DatasetDoc } from '@/engine/api';
import { editDoc } from '@/state/docs';
import * as dialogs from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { startRun } from './start';
import { stateOf } from './tab';

const dataset: DatasetDoc & { kind: 'dataset' } = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [],
  views: [{ id: 'v1', name: 'Huế', description: '', query: 'SELECT 1' }],
};

test('a half-edited view asks to save before running with it, since the engine reads the query from the file', async () => {
  const engine = fakeEngine();
  fillWorld([{ id: 'd1', doc: dataset, open: true }]);
  editDoc<'dataset'>('d1', ({ views }) => ({
    views: views.map((view) => ({ ...view, query: 'SELECT 2' })),
  }));
  const confirm = vi.spyOn(dialogs, 'confirm').mockResolvedValue(false);

  const rows = { dataset: 'd1', view: 'v1', params: [] };
  await startRun('kho', { targets: [], config: { ...stateOf('kho').config, rows } });

  expect(confirm).toHaveBeenCalledWith(
    expect.objectContaining({ title: '“Khách” has unsaved changes' }),
  );
  expect(engine.paramsOf('run.start')).toEqual([]);
});
