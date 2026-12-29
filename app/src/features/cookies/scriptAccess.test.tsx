import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Ask, CookieGrantView } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { listenForAsks } from './asks';
import { ScriptAccess } from './ScriptAccess';

listenForAsks();

const reading: Ask = {
  id: 7,
  run: null,
  about: {
    type: 'cookies',
    owner: 'Đơn hàng',
    single: false,
    place: 'Xem đơn',
    source: "await pm.cookies.jar().get('https://ngan-hang.vn', 'phien');",
    phase: 'afterResponse',
    request: 'Xem đơn',
    host: 'ngan-hang.vn',
    changed: false,
  },
};

it("says which host's cookies the script wants to read, and an accidental Enter refuses", async () => {
  const engine = fakeEngine();
  fillWorld();
  render(<DialogHost />);
  await act(async () => engine.emit({ type: 'asked', ask: reading }));
  const question = await screen.findByRole('dialog', { name: 'Let a script read cookies?' });
  expect(question).toHaveTextContent('read the cookies of ngan-hang.vn');
  expect(question).toHaveTextContent('Xem đơn, after the response');
  await waitFor(() => expect(screen.getByRole('button', { name: 'Deny' })).toHaveFocus());
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(engine.paramsOf('asks.answer')).toEqual([{ id: 7, answer: 'deny' }]));
});

it('lists places allowed to read cookies without asking, each revocable', async () => {
  let grants: CookieGrantView[] = [
    { owner: 'c1', name: 'Đơn hàng', host: 'ngan-hang.vn', at: Date.now() },
  ];
  const engine = fakeEngine({
    'cookies.grants': () => grants,
    'cookies.revoke': () => {
      grants = [];
      engine.emit({ type: 'cookiesChanged' });
      return null;
    },
  });
  fillWorld();
  render(
    <>
      <ScriptAccess />
      <ToastHost />
    </>,
  );
  await userEvent.click(
    await screen.findByText('Scripts that can read cookies without asking (1)'),
  );
  const revoke = 'Revoke access to ngan-hang.vn cookies for Đơn hàng';
  await userEvent.click(screen.getByRole('button', { name: revoke }));
  expect(engine.paramsOf('cookies.revoke')).toEqual([{ owner: 'c1', host: 'ngan-hang.vn' }]);
  await waitFor(() => expect(screen.queryByText(/without asking/)).not.toBeInTheDocument());
});
