import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { DatasetLook, Doc } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { addSource } from './AddSourceDialog';

const look: DatasetLook = {
  kind: 'csv',
  options: {},
  sheets: [],
  columns: [{ name: 'ten', kind: 'text' }],
  rows: [['Lan']],
  ragged: 0,
  size: 100,
};

const doc: Doc = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [{ id: 's1', name: 'cu', kind: 'file', path: 'cu.csv' }],
  views: [{ id: 'v1', name: 'Huế', description: '', query: 'SELECT 1' }],
};

function start(extra: Parameters<typeof fakeEngine>[0] = {}) {
  const engine = fakeEngine({
    'dataset.look': () => look,
    'dataset.take': () => ({ path: 'datasets/files/moi.csv' }),
    'item.read': () => ({ doc, revision: '1', path: '', ancestors: [] }) as never,
    'item.save': () => ({ revision: '2' }) as never,
    ...extra,
  });
  fillWorld([{ id: 'd1', doc, open: true }]);
  render(<DialogHost onBroken={() => {}} />);
  return engine;
}

test('a new source cannot take the name of an existing view', async () => {
  start();
  void addSource({ path: '/tmp/huế.csv', dataset: 'd1', dropped: false });
  const name = await screen.findByRole('textbox', { name: 'Table name in SQL' });
  expect(name).toHaveValue('huế_2');

  await userEvent.clear(name);
  await userEvent.type(name, 'HUẾ');

  expect(
    screen.getByText('This dataset already has a source or view with that name'),
  ).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Add source' })).toBeDisabled();
});

test('adding a file from the run screen gives a view named differently from the source', async () => {
  const engine = start();
  const added = addSource({ path: '/tmp/moi.csv', dataset: 'd1', dropped: false, stay: true });
  await screen.findAllByRole('cell', { name: 'Lan' });
  await userEvent.click(screen.getAllByRole('button', { name: 'Add source' }).at(-1) as Element);

  await vi.waitFor(() => expect(engine.paramsOf('item.save')).toHaveLength(1));
  const saved = engine.paramsOf('item.save')[0]?.doc as typeof doc;
  expect(saved.views.map((view) => view.name)).toEqual(['Huế', 'All rows of moi']);
  expect(await added).toEqual({ dataset: 'd1', part: saved.views[1]?.id });
});
