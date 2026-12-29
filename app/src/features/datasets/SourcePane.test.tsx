import { render, screen } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { DatasetLook, SourceDoc } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { SourcePane } from './SourcePane';

const source: SourceDoc = { id: 's1', name: 'lon', kind: 'file', path: 'datasets/files/lon.csv' };

const look: DatasetLook = {
  kind: 'csv',
  options: {},
  sheets: [],
  columns: [{ name: 'ten', kind: 'text' }],
  rows: [['Khách 1']],
  ragged: 0,
  size: 10_000_000,
};

test('a large file shows its first rows while still loading', async () => {
  const engine = fakeEngine({
    'dataset.query': () => new Promise(() => {}),
    'dataset.look': () => look,
  });
  render(
    <SourcePane
      id="d1"
      doc={{ name: 'Lớn', description: '', sources: [source], views: [] }}
      source={source}
    />,
  );
  await vi.waitFor(() => expect(engine.paramsOf('dataset.query')).toHaveLength(1));
  expect(screen.queryByRole('cell', { name: 'Khách 1' })).toBeNull();
  const job = engine.paramsOf('dataset.query')[0]?.job ?? '';

  engine.emit({ type: 'dataProgress', job, source: 'lon', done: 1, total: 10 });

  expect(await screen.findByRole('cell', { name: 'Khách 1' })).toBeVisible();
  expect(engine.paramsOf('dataset.look')).toEqual([{ path: source.path, options: {} }]);
});
