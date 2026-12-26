import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { TokenView } from '@/engine/api';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { TokensTab } from './TokensTab';

const token: TokenView = {
  id: 't1',
  active: true,
  name: 'Sách',
  from: { type: 'provider', grant: 'authorization_code', host: 'login.example.com' },
  account: null,
  scope: null,
  obtainedAt: 1,
  expiresAt: null,
  canRefresh: true,
  hasIdToken: false,
  hasRefreshToken: true,
};

test('làm mới bằng bàn phím xong thì phím vẫn ở nút đó', async () => {
  fakeEngine({
    'token.list': () => [token],
    'token.details': () => ({ token, access: null, idToken: null }),
    // Trình duyệt thật bỏ focus của nút vừa bị khóa, jsdom thì không.
    'token.refresh': () => {
      (document.activeElement as HTMLElement).blur();
      return token;
    },
  });
  fillWorld();
  render(<TokensTab />);
  const refresh = await screen.findByRole('button', { name: 'Làm mới' });
  refresh.focus();
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(refresh).toHaveFocus());
});

test('giá trị đang xem chỉ bị che lại khi chính token đó đổi', async () => {
  let tokens = [token];
  const engine = fakeEngine({
    'token.list': () => tokens,
    'token.details': () => ({ token, access: null, idToken: null }),
    'token.reveal': () => ({ access: 'ma-1', idToken: null, refresh: 'ma-lam-moi' }),
  });
  fillWorld();
  render(<TokensTab />);
  await userEvent.click(await screen.findByRole('button', { name: 'Hiện Refresh token' }));
  expect(await screen.findByText('ma-lam-moi')).toBeVisible();
  const lists = () => engine.paramsOf('token.list').length;

  const before = lists();
  act(() => engine.emit({ type: 'valuesChanged', scopes: [] }));
  await waitFor(() => expect(lists()).toBeGreaterThan(before));
  expect(screen.getByText('ma-lam-moi')).toBeVisible();

  tokens = [{ ...token, obtainedAt: 2 }];
  act(() => engine.emit({ type: 'tokensChanged' }));
  await waitFor(() => expect(screen.queryByText('ma-lam-moi')).toBeNull());
});
