import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { TreeNode, TreeView } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { TakeDialog } from './TakeDialog';

const node = (id: string, kind: TreeNode['kind'], change: Partial<TreeNode> = {}) =>
  ({ id, kind, name: id, parent: null, children: [], problem: null, ...change }) as TreeNode;

const inside: TreeView = {
  collections: ['Đơn', 'Hỏng'],
  environments: ['Dev'],
  mocks: [],
  nodes: {
    Đơn: node('Đơn', 'collection', { children: ['Xem'] }),
    Xem: node('Xem', 'request', { parent: 'Đơn', method: 'GET' }),
    Hỏng: node('Hỏng', 'collection', {
      problem: { message: 'sai thụt dòng', line: 3, column: null, path: '' },
    }),
    Dev: node('Dev', 'environment'),
  },
};

it('view inside, choose several things, and broken ones cannot be chosen', async () => {
  const close = vi.fn();
  const engine = fakeEngine({
    'workspace.peek': () => inside,
    'item.copyTo': ({ ids }) => {
      if (ids.length > 1) throw new Error('Ổ đĩa đầy');
      return { ids, created: ids, trash: [], detached: 0, secrets: [], files: [], kept: [] };
    },
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
  });
  fillKnown([known('dang-mo'), known('nguon'), known('mat', { presence: 'missing' })]);
  render(<TakeDialog close={close} />);

  await userEvent.click(await screen.findByRole('button', { name: 'Show what is in Đơn' }));
  expect(screen.getByText('Xem')).toBeInTheDocument();
  expect(screen.getByText('1 request')).toBeInTheDocument();
  expect(screen.getByRole('checkbox', { name: 'Hỏng' })).toHaveAttribute('aria-disabled', 'true');
  expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled();

  await userEvent.click(screen.getByRole('checkbox', { name: 'Đơn' }));
  await userEvent.click(screen.getByRole('checkbox', { name: 'Dev' }));
  await userEvent.click(screen.getByRole('button', { name: 'Add 2 items' }));
  expect(await screen.findByText(/Ổ đĩa đầy/)).toBeInTheDocument();
  expect(close).not.toHaveBeenCalled();

  await userEvent.click(screen.getByRole('checkbox', { name: 'Dev' }));
  await userEvent.click(screen.getByRole('button', { name: 'Add 1 item' }));
  await vi.waitFor(() => expect(close).toHaveBeenCalled());
  expect(engine.paramsOf('item.copyTo').at(-1)).toEqual({
    ids: ['Đơn'],
    from: '/du-an/nguon',
    place: {},
  });
});
