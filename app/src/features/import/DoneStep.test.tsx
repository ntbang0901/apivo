import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { provideTools } from '@/editor/tools';
import { blankCollection } from '@/state/blank';
import { fillWorld } from '../../../tests/world';
import { DoneStep } from './DoneStep';

it('a note about a renamed variable opens that variable, not only its collection', async () => {
  fillWorld([{ id: 'shop', doc: { kind: 'collection', ...blankCollection('Shop') } }]);
  const open = vi.fn();
  const leave = vi.fn();
  provideTools({ open });
  const note = { file: 'a.json', place: 'host', text: 'renamed', item: 'shop' };
  render(
    <DoneStep
      notes={[
        { ...note, variable: 'host 2' },
        { ...note, place: 'Books', variable: null },
      ]}
      unlisted={0}
      onLeave={leave}
    />,
  );
  await userEvent.click(screen.getByRole('button', { name: /Books/ }));
  expect(open).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('button', { name: /host/ }));
  expect(open).toHaveBeenCalledWith('shop', 'host 2');
  expect(leave).toHaveBeenCalledTimes(2);
});
