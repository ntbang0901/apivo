import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Ask } from '@/engine/api';
import { showAsks, useAsks } from '@/state/asks';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import './sentAlong';

const login = (id: number, run: number | null = null): Ask => ({
  id,
  run,
  about: {
    type: 'questions',
    request: 'Đăng nhập',
    questions: [{ name: 'Mã OTP', default: null, options: [], masked: false }],
  },
});

function start() {
  const engine = fakeEngine();
  fillWorld();
  render(<DialogHost />);
  return {
    ask: (ask: Ask) => act(async () => engine.emit({ type: 'asked', ask })),
    withdraw: (id: number) => act(async () => engine.emit({ type: 'askClosed', id })),
    answers: () => engine.paramsOf('asks.answer'),
  };
}

const dialog = () => screen.findByRole('dialog', { name: 'Fill in for “Đăng nhập”' });
const gone = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

it('a sent-along request with a question shows the dialog, and Enter answers', async () => {
  const { ask, withdraw, answers } = start();
  await ask(login(1));
  expect(await dialog()).toHaveTextContent(
    'This request is sent too because another one needs its response',
  );
  expect(screen.queryByRole('button', { name: 'Later' })).toBeNull();
  await userEvent.type(screen.getByLabelText('Mã OTP'), '123456{Enter}');
  await gone();
  expect(answers()).toEqual([{ id: 1, answer: { filled: { 'Mã OTP': '123456' } } }]);
  // The engine withdraws the question after getting the answer.
  await withdraw(1);
});

it('while running a collection it can be set aside and reopened, and Cancel declines', async () => {
  const { ask, answers } = start();
  await ask(login(2, 7));
  await dialog();
  await userEvent.click(screen.getByRole('button', { name: 'Later' }));
  await gone();
  expect(answers()).toEqual([]);

  await act(async () => showAsks(useAsks.getState().list));
  await dialog();
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await gone();
  expect(answers()).toEqual([{ id: 2, answer: 'deny' }]);
});

it('a cancelled send puts the dialog away without answering for it', async () => {
  const { ask, withdraw, answers } = start();
  await ask(login(3));
  await dialog();
  await withdraw(3);
  await gone();
  expect(answers()).toEqual([]);
});
