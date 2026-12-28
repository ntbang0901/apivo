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

it('request được gửi kèm hỏi thì hiện hộp, Enter là trả lời', async () => {
  const { ask, withdraw, answers } = start();
  await ask(login(1));
  expect(await dialog()).toHaveTextContent(
    'This request is sent too because another one needs its response',
  );
  expect(screen.queryByRole('button', { name: 'Later' })).toBeNull();
  await userEvent.type(screen.getByLabelText('Mã OTP'), '123456{Enter}');
  await gone();
  expect(answers()).toEqual([{ id: 1, answer: { filled: { 'Mã OTP': '123456' } } }]);
  // Phần ruột rút câu hỏi lại sau khi nhận câu trả lời.
  await withdraw(1);
});

it('đang chạy collection thì cất đi rồi mở lại được, còn Hủy là không trả lời', async () => {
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

it('lần gửi đã bị hủy thì cất hộp, không trả lời thay', async () => {
  const { ask, withdraw, answers } = start();
  await ask(login(3));
  await dialog();
  await withdraw(3);
  await gone();
  expect(answers()).toEqual([]);
});
