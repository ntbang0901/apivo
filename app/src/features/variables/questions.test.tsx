import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Asked, Outgoing } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { type Asking, newAsking, passGates } from '@/state/gates';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import './questions';

const request: Outgoing = {
  doc: { kind: 'request', ...blankRequest({ url: 'https://a.test' }) },
};
const question = (name: string, extra: Partial<Asked> = {}): Asked => ({
  name,
  default: null,
  options: [],
  masked: false,
  ...extra,
});

function start(questions: Asked[], asking?: Asking) {
  fakeEngine({ 'request.questions': () => questions });
  return passGates({ send: request }, asking);
}

it('with no questions it sends straight away, opening nothing', async () => {
  fillWorld();
  render(<DialogHost />);
  expect(await start([])).toEqual({});
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks once for all values and remembers them next time, except passwords', async () => {
  fillWorld();
  render(<DialogHost />);
  const list = [
    question('Mã OTP'),
    question('PIN', { masked: true }),
    question('Kho', { default: 'HN' }),
  ];
  const first = start(list);
  expect(await screen.findByLabelText('Mã OTP')).toHaveFocus();
  expect(screen.getByLabelText('PIN')).toHaveAttribute('type', 'password');
  await userEvent.keyboard('123456');
  await userEvent.type(screen.getByLabelText('PIN'), '99');
  await userEvent.keyboard('{Enter}');
  expect((await first)?.answers).toEqual({ 'Mã OTP': '123456', PIN: '99', Kho: 'HN' });

  const second = start(list);
  expect(await screen.findByLabelText('Mã OTP')).toHaveValue('123456');
  expect(screen.getByLabelText('PIN')).toHaveValue('');
  await userEvent.keyboard('{Escape}');
  expect(await second).toBeNull();
});

it('when the first question is a choice list focus sits there; choose by key and Enter sends', async () => {
  fillWorld();
  render(<DialogHost />);
  const sent = start([
    question('Miền', { options: ['Bắc', 'Nam'] }),
    question('Khóa', { masked: true }),
  ]);
  const first = await screen.findByRole('combobox', { name: 'Miền' });
  await waitFor(() => expect(first).toHaveFocus());
  await userEvent.keyboard('{ArrowDown}');
  // The list shows a moment before it takes the keyboard, and a key in between is lost.
  await waitFor(() => expect(screen.getByRole('option', { name: 'Bắc' })).toHaveFocus());
  await userEvent.keyboard('{ArrowDown}{Enter}');
  await waitFor(() => expect(first).toHaveTextContent('Nam'));
  await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull());
  first.focus();
  await userEvent.keyboard('{Enter}');
  expect((await sent)?.answers).toEqual({ Miền: 'Nam', Khóa: '' });
});

it('resending several requests asks each name only once', async () => {
  fillWorld();
  render(<DialogHost />);
  const asking = newAsking();
  asking.answers['Mã OTP'] = '1';
  const passed = await start([question('Mã OTP')], asking);
  expect(passed?.answers).toEqual({ 'Mã OTP': '1' });
  expect(screen.queryByRole('dialog')).toBeNull();
});
