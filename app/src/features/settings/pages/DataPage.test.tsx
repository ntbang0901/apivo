import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { DataPage } from './DataPage';

const days = () => screen.getByRole('textbox', { name: 'Keep deleted items in the trash' });
const saved = () => useSettings.getState().trashDays;

test('a half-typed number of days has no effect, since a smaller number deletes old things', async () => {
  fakeEngine();
  fillWorld([], { trashDays: 30 });
  render(<DataPage />);
  await userEvent.clear(days());
  expect(days()).toHaveValue('');
  await userEvent.tab();
  expect(days()).toHaveValue('30');
  await userEvent.clear(days());
  await userEvent.type(days(), '7');
  expect(saved()).toBe(30);
  await userEvent.type(days(), '5{Enter}');
  expect(saved()).toBe(75);
});

test('typing 0 keeps forever', async () => {
  fakeEngine();
  fillWorld([], { trashDays: 30 });
  render(<DataPage />);
  await userEvent.clear(days());
  await userEvent.type(days(), '0{Enter}');
  expect(saved()).toBe(0);
  expect(days()).toHaveValue('0');
});
