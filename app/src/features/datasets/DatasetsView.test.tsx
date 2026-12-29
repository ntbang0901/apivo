import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { TreeNode } from '@/engine/api';
import { platform } from '@/platform';
import { fillTree } from '@/state/tree';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { DatasetsView } from './DatasetsView';

const node: TreeNode = {
  id: 'd1',
  kind: 'dataset',
  name: 'Khách',
  parent: null,
  children: [],
  revision: '1',
  method: null,
  url: null,
  tags: [],
  status: null,
  color: null,
  examples: [],
  problem: null,
};

function start(answers: Parameters<typeof fakeEngine>[0] = {}) {
  const engine = fakeEngine(answers);
  fillWorld();
  fillTree({
    collections: [],
    environments: [],
    datasets: ['d1'],
    mocks: [],
    nodes: { d1: node },
  });
  render(<DatasetsView />);
  return engine;
}

test('a dataset whose data file is missing is marked at once, before opening it', async () => {
  const engine = start({
    'dataset.broken': () => [{ id: 'd1', message: 'không thấy file a.csv' }],
  });

  expect(await screen.findByLabelText('A source has a problem')).toBeInTheDocument();

  engine.emit({ type: 'dataFilesChanged' });
  await vi.waitFor(() => expect(engine.paramsOf('dataset.broken')).toHaveLength(2));
});

test('adding a source from the menu of an unopened dataset still asks for a file', async () => {
  const pick = vi.spyOn(platform, 'pickFiles').mockResolvedValue([]);
  start({
    'item.read': () => ({
      id: 'd1',
      kind: 'dataset',
      path: 'datasets/khach/dataset.yaml',
      ancestors: [],
      doc: { kind: 'dataset', name: 'Khách', description: '', sources: [], views: [] },
      revision: '1',
    }),
  });

  await userEvent.click(screen.getByRole('button', { name: 'More actions for Khách' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Add a source from a file…' }));

  await vi.waitFor(() => expect(pick).toHaveBeenCalled());
});
