import { expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { useTabs } from '@/state/tabs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { collections } from './index';

const canMove = () => collections.commands?.find(({ id }) => id === 'item.move')?.enabled?.();

it('a dataset cannot move to another workspace, since its data files stay behind', () => {
  fakeEngine({});
  fillWorld([
    { id: 'xem', doc: { kind: 'request', ...blankRequest({}) } },
    {
      id: 'khach',
      doc: { kind: 'dataset', name: 'Khách', description: '', sources: [], views: [] },
    },
  ]);
  useTabs.setState({ active: { type: 'item', id: 'xem' } });
  expect(canMove()).toBe(true);
  useTabs.setState({ active: { type: 'item', id: 'khach' } });
  expect(canMove()).toBe(false);
});
