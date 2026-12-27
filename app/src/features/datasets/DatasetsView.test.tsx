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

test('file dữ liệu bị mất thì dataset có dấu ngay, chưa cần mở', async () => {
  const engine = start({
    'dataset.broken': () => [{ id: 'd1', message: 'không thấy file a.csv' }],
  });

  expect(await screen.findByLabelText('Có nguồn hỏng')).toBeInTheDocument();

  engine.emit({ type: 'dataFilesChanged' });
  await vi.waitFor(() => expect(engine.paramsOf('dataset.broken')).toHaveLength(2));
});

test('thêm nguồn từ menu của dataset chưa mở vẫn hỏi file', async () => {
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

  await userEvent.click(screen.getByRole('button', { name: 'Việc khác với Khách' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Thêm nguồn từ file…' }));

  await vi.waitFor(() => expect(pick).toHaveBeenCalled());
});
