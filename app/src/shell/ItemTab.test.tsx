import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { fillTree } from '@/state/tree';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { ItemTab } from './ItemTab';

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
