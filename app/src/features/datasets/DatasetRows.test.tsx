import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, test, vi } from 'vitest';
import type { DatasetDoc, RunConfig, RunRows, RunRowsPreview } from '@/engine/api';
import { editDoc } from '@/state/docs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { DatasetRows } from './DatasetRows';

const doc: DatasetDoc & { kind: 'dataset' } = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [{ id: 'nguon 1', name: 'khach', kind: 'file', path: 'khach.csv' }],
  views: [
    { id: 'view của Huế', name: 'Huế', description: '', query: 'SELECT 1' },
    { id: 'v2', name: 'theo nơi', description: '', query: 'SELECT ?' },
  ],
};
const answer = (cell: string): RunRowsPreview => ({ columns: ['ten'], rows: [[cell]], total: 1 });

function start(preview: () => Promise<RunRowsPreview>, first: RunRows | null = null) {
  const engine = fakeEngine({ 'dataset.preview': preview });
  fillWorld([{ id: 'd 1', doc, open: true }]);
  const seen: unknown[] = [];
  function Screen() {
    const [rows, setRows] = useState(first);
    return (
      <DatasetRows
        config={{ rows } as RunConfig}
        change={(patch) => {
          seen.push(patch.rows);
          setRows(patch.rows ?? null);
        }}
        onRows={() => {}}
      />
    );
  }
  render(<Screen />);
  return { engine, seen };
}

test('a hand-written ID with spaces still picks the right view', async () => {
  const { seen } = start(async () => answer('An'));

  await userEvent.click(screen.getByRole('combobox', { name: 'View used as data' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Khách / Huế' }));

  expect(seen).toEqual([{ dataset: 'd 1', view: 'view của Huế', params: [] }]);
});

test("editing a view's query previews the edited query, and old rows stay until new ones arrive", async () => {
  let finish = (_: RunRowsPreview) => {};
  let asked = 0;
  const { engine } = start(
    () =>
      asked++
        ? new Promise((done) => {
            finish = done;
          })
        : Promise.resolve(answer('An')),
    { dataset: 'd 1', view: 'view của Huế', params: [] },
  );
  await screen.findByRole('cell', { name: 'An' });

  act(() =>
    editDoc<'dataset'>('d 1', ({ views }) => ({
      views: views.map((view) => ({ ...view, query: 'SELECT 2' })),
    })),
  );
  await vi.waitFor(() => expect(asked).toBe(2));
  expect(engine.paramsOf('dataset.preview')[1]?.doc?.views[0]?.query).toBe('SELECT 2');
  expect(screen.getByRole('cell', { name: 'An' })).toBeInTheDocument();

  act(() => finish(answer('Bình')));
  expect(await screen.findByRole('cell', { name: 'Bình' })).toBeInTheDocument();
});

test('a view with unfilled parameters asks for them rather than reporting an error', async () => {
  const { engine, seen } = start(async () => answer('An'), {
    dataset: 'd 1',
    view: 'v2',
    params: [],
  });
  expect(screen.getByText('Fill in the parameters to see the rows here.')).toBeInTheDocument();
  expect(engine.paramsOf('dataset.preview')).toHaveLength(0);

  await userEvent.type(screen.getByRole('textbox', { name: 'Parameter 1' }), 'H');

  expect(seen.at(-1)).toEqual({ dataset: 'd 1', view: 'v2', params: ['H'] });
  expect(await screen.findByRole('cell', { name: 'An' })).toBeInTheDocument();
});
