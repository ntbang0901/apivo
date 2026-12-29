import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, vi } from 'vitest';
import type { Places } from '@/engine/api';
import { blankCollection } from '@/state/blank';
import { TooltipProvider } from '@/ui/Tooltip';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld, type Item } from '../../../tests/world';
import { PlaceField, TO_BE_MADE } from './PlaceField';

const place = (id: string, name: string): Item => ({
  id,
  doc: { kind: 'collection', ...blankCollection(name) },
});

function Here() {
  const [at, setAt] = useState<string | null>(null);
  return <PlaceField label="Nơi đặt" value={at} onChange={setAt} />;
}

const focused = (element: HTMLElement) => vi.waitFor(() => expect(element).toHaveFocus());

it('gives the keyboard back to the button after Escape in the name field', async () => {
  fakeEngine();
  fillWorld([place('a', 'Shop')]);
  render(<Here />);
  const button = screen.getByRole('button', { name: 'New collection' });
  await userEvent.click(button);
  await focused(screen.getByRole('textbox', { name: 'New collection name' }));
  await userEvent.keyboard('{Escape}');
  await focused(button);
});

it('creates a place once however often Enter is pressed, then goes to the search field', async () => {
  let answer = () => {};
  const engine = fakeEngine({
    'item.create': () =>
      new Promise((resolve) => {
        answer = () => resolve({ id: 'new' } as never);
      }),
  });
  fillWorld([place('a', 'Shop')]);
  render(<Here />);
  await userEvent.click(screen.getByRole('button', { name: 'New collection' }));
  await userEvent.keyboard('Fresh{Enter}{Enter}');
  expect(engine.paramsOf('item.create')).toHaveLength(1);
  await act(async () => {
    fillWorld([place('a', 'Shop'), place('new', 'Fresh')]);
    answer();
  });
  await focused(screen.getByRole('searchbox'));
  expect(screen.getByRole('button', { name: 'Fresh' })).toHaveAttribute('aria-current');
});

it('goes back up to the search field from the first row', async () => {
  fakeEngine();
  fillWorld([place('a', 'Shop')]);
  render(<Here />);
  await userEvent.click(screen.getByRole('searchbox'));
  await userEvent.keyboard('{ArrowDown}');
  expect(screen.getByRole('button', { name: 'Shop' })).toHaveFocus();
  await userEvent.keyboard('{ArrowUp}');
  expect(screen.getByRole('searchbox')).toHaveFocus();
});

it('says why no folder can be made in another workspace instead of hiding the button', async () => {
  fakeEngine();
  fillWorld([]);
  const places = { collections: [], nodes: {} } as unknown as Places;
  render(
    <TooltipProvider>
      <PlaceField
        label="Nơi đặt"
        value={TO_BE_MADE}
        onChange={() => {}}
        elsewhere={{ places, made: 'Fresh', onMake: () => {} }}
      />
    </TooltipProvider>,
  );
  const button = screen.getByRole('button', { name: 'New folder' });
  expect(button).toHaveAttribute('aria-disabled', 'true');
  act(() => button.focus());
  expect(
    await screen.findByText('In another workspace you can only create a collection'),
  ).toBeVisible();
});

it('Enter takes the place once there is nothing left to go into', async () => {
  fakeEngine();
  fillWorld([place('a', 'Shop')]);
  const submit = vi.fn((event) => event.preventDefault());
  render(
    <form onSubmit={submit}>
      <Here />
      <button type="submit">Lưu</button>
    </form>,
  );
  await userEvent.click(screen.getByRole('searchbox'));
  await userEvent.keyboard('{Enter}');
  expect(submit).not.toHaveBeenCalled();
  await userEvent.keyboard('sho{Enter}');
  expect(submit).not.toHaveBeenCalled();
  expect(screen.getByRole('button', { name: 'Shop' })).toHaveAttribute('aria-current');
  await userEvent.keyboard('{Enter}');
  expect(submit).toHaveBeenCalledOnce();
  screen.getByText('Nothing here yet. It will go here.').parentElement?.focus();
  await userEvent.keyboard('{Enter}');
  expect(submit).toHaveBeenCalledTimes(2);
});
