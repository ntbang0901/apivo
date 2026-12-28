import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { fillTree } from '@/state/tree';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { ItemTab } from './ItemTab';
import { register } from './registry';

register({ id: 'test', editors: { request: () => <button type="button">Gửi</button> } });

it('a broken file shows the message and the place of the mistake on separate lines', async () => {
  fakeEngine({
    'item.read': () => {
      throw new Error('file sai cú pháp');
    },
  });
  fillWorld();
  const path = '/a/rất/dài/collections/shop/broken-file.yaml';
  fillTree({
    collections: [],
    environments: [],
    mocks: [],
    nodes: {
      x: { id: 'x', problem: { path, line: 3, message: 'thiếu dấu hai chấm' } },
    } as never,
  });
  render(<ItemTab tab={{ type: 'item', id: 'x' }} />);
  expect(await screen.findByText('thiếu dấu hai chấm')).toHaveProperty('tagName', 'P');
  expect(screen.getByTitle(`${path}:3`)).toBeVisible();
});

it('reading a broken file again says it is still broken, then hands the keyboard to the item', async () => {
  let isBroken = true;
  fakeEngine({
    'item.read': () => {
      if (isBroken) throw new Error('file sai cú pháp');
      return { id: 'y', doc: { kind: 'request', ...blankRequest() }, revision: '1' } as never;
    },
  });
  fillWorld();
  render(
    <>
      <ItemTab tab={{ type: 'item', id: 'y' }} />
      <ToastHost />
    </>,
  );
  const again = await screen.findByRole('button', { name: 'Reload' });
  await userEvent.click(again);
  expect((await screen.findAllByText('This file still cannot be read')).length).toBeGreaterThan(0);
  expect(again).toHaveFocus();
  isBroken = false;
  await userEvent.click(again);
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Reload' })).toBeNull());
  await waitFor(() => expect(screen.getByRole('button', { name: 'Gửi' })).toHaveFocus());
});
