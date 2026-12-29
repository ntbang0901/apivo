import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { Kind, TreeNode } from '@/engine/api';
import { useTree } from '@/state/tree';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known, moveTo } from '../../../tests/workspaces';
import { moveItems } from './items';

const node = (id: string, kind: Kind, name: string, parent: string | null = null) =>
  ({ id, kind, name, parent, children: [] }) as unknown as TreeNode;

beforeEach(() => {
  useTree.setState({
    nodes: {
      shop: node('shop', 'collection', 'Cửa hàng'),
      store: node('store', 'collection', 'Kho'),
      list: node('list', 'folder', 'Danh sách', 'shop'),
      one: node('one', 'request', 'Xem đơn', 'shop'),
    },
  });
});

const brought = { scope: 'store', names: ['goc', 'khoa'] };
const engine = (variables = [{ name: 'Cửa hàng', variables: ['goc', 'khoa'] }]) =>
  fakeEngine({
    'item.needs': () => ({ environments: [], secrets: [], variables, unsaved: [] }),
    'item.move': ({ bring }) => ({ undo: [], brought: bring ? brought : null }),
  });

const move = async (parent: string) => {
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  let done: Promise<boolean> | undefined;
  act(() => {
    done = moveItems(['one'], { parent });
  });
  return { done: () => done };
};

test('moving to a collection lacking a used variable asks, and agreeing copies it', async () => {
  const { paramsOf } = engine();
  const { done } = await move('store');

  expect(await screen.findByRole('dialog')).toHaveTextContent('goc, khoa (Cửa hàng)');
  expect(paramsOf('item.needs')).toEqual([{ ids: ['one'], into: 'store' }]);
  expect(paramsOf('item.move')).toEqual([]);
  await userEvent.click(screen.getByRole('button', { name: 'Move' }));
  expect(await done()).toBe(true);
  expect(paramsOf('item.move')).toEqual([
    { ids: ['one'], place: { parent: 'store' }, bring: true },
  ]);

  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  await waitFor(() => expect(paramsOf('item.putBack')).toEqual([{ places: [], brought }]));
});

test('with variable copying unchecked it only moves, and the message names what stays behind', async () => {
  const { paramsOf } = engine();
  const { done } = await move('store');

  await userEvent.click(await screen.findByRole('checkbox', { name: /Copy these variables/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Move' }));
  expect(await done()).toBe(true);
  expect(paramsOf('item.move')).toEqual([{ ids: ['one'], place: { parent: 'store' } }]);
  const notes = await screen.findAllByText('Variables not copied: goc, khoa (Cửa hàng).');
  expect(notes.length).toBeGreaterThan(0);
});

test('changing your mind moves nothing', async () => {
  const { paramsOf } = engine();
  const { done } = await move('store');

  await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
  expect(await done()).toBe(false);
  expect(paramsOf('item.move')).toEqual([]);
});

test('losing no variable or staying in the same collection moves at once', async () => {
  const { paramsOf } = engine([]);
  const inside = await move('list');
  expect(await inside.done()).toBe(true);
  expect(paramsOf('item.needs')).toEqual([]);

  act(() => {
    void moveItems(['one'], { parent: 'store' });
  });
  await waitFor(() => expect(paramsOf('item.move')).toHaveLength(2));
  expect(screen.queryByRole('button', { name: 'Cancel' })).not.toBeInTheDocument();
});

test('switching workspaces while asked, agreeing moves nothing there', async () => {
  const { paramsOf } = engine();
  fillKnown([known('cu')]);
  const { done } = await move('store');

  const yes = await screen.findByRole('button', { name: 'Move' });
  act(() => moveTo('moi'));
  await userEvent.click(yes);
  expect(await done()).toBe(false);
  expect(paramsOf('item.move')).toEqual([]);
});
