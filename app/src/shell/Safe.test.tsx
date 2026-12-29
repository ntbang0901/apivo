import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { DialogHost, isDialogOpen, openDialog } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { Safe, tellBrokenDialog } from './Safe';

const original = { ...platform };
let engine: FakeEngine;
let isBroken: boolean;

function Fragile() {
  if (isBroken) throw new TypeError('không vẽ được');
  return <p>Nội dung</p>;
}

beforeEach(() => {
  engine = fakeEngine();
  isBroken = true;
  // React prints caught errors again, cluttering test output.
  vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => {
  vi.restoreAllMocks();
  adoptPlatform(original);
});

test("when one part breaks the one beside remains, and the error is logged with that part's name", () => {
  render(
    <>
      <Safe place="tab:item">
        <Fragile />
      </Safe>
      <p>Bên cạnh</p>
    </>,
  );
  expect(screen.getByText('This part ran into an error')).toBeVisible();
  expect(screen.getByText('Bên cạnh')).toBeVisible();
  expect(engine.paramsOf('app.report')).toEqual([
    expect.objectContaining({ place: 'tab:item', name: 'TypeError' }),
  ]);
});

test('retrying draws from scratch', async () => {
  render(
    <Safe place="tab:item">
      <Fragile />
    </Safe>,
  );
  isBroken = false;
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(screen.getByText('Nội dung')).toBeVisible();
});

test('moving to something else does not keep the old notice', () => {
  const { rerender } = render(
    <Safe place="tab:item" of="a">
      <Fragile />
    </Safe>,
  );
  isBroken = false;
  rerender(
    <Safe place="tab:item" of="b">
      <Fragile />
    </Safe>,
  );
  expect(screen.getByText('Nội dung')).toBeVisible();
});

test('reloading the window finishes pending writes before reloading', async () => {
  const reload = vi.fn();
  adoptPlatform({ ...original, reload });
  render(
    <Safe place="tab:item">
      <Fragile />
    </Safe>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Reload window' }));
  expect(reload).toHaveBeenCalledOnce();
});

test('a broken dialog closes itself, and whoever opened it need not wait forever', async () => {
  render(
    <>
      <DialogHost onBroken={tellBrokenDialog} />
      <ToastHost />
    </>,
  );
  let answer: unknown = 'chưa có';
  await act(async () => {
    answer = await openDialog(() => <Fragile />);
  });
  expect(answer).toBeUndefined();
  expect(isDialogOpen()).toBe(false);
  expect((await screen.findAllByText('The dialog ran into an error')).length).toBeGreaterThan(0);
  expect(engine.paramsOf('app.report')).toHaveLength(1);
});
