import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { ItemContext } from '@/editor/place';
import type { AuthDoc } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { InheritedToken } from './InheritedToken';

const auth = { type: 'loginRequest', request: 'dang-nhap', path: '$.token' } as AuthDoc;
const token = {
  id: 't1',
  active: true,
  name: 'Đăng nhập',
  from: { type: 'request', request: 'dang-nhap' },
  account: null,
  scope: null,
  obtainedAt: 1,
  expiresAt: null,
  canRefresh: false,
  hasIdToken: false,
  hasRefreshToken: false,
} as const;

const draw = (id: string) => {
  const engine = fakeEngine({
    'token.status': () => ({
      tokens: [token],
      problem: null,
      missing: [],
      listens: false,
      profile: null,
    }),
  });
  fillWorld();
  render(
    <ItemContext value={id}>
      <InheritedToken auth={auth} place="cua-hang" />
    </ItemContext>,
  );
  return engine;
};

test('request nhận kiểu đăng nhập của collection thấy token đang dùng và bỏ được nó', async () => {
  const engine = draw('don-hang');
  await userEvent.click(
    await screen.findByRole('button', { name: 'Drop token and sign in again' }),
  );
  expect(engine.paramsOf('token.remove')).toEqual([{ ids: ['t1'] }]);
});

test('chính request đăng nhập được gửi không kèm token nên không hiện gì', () => {
  draw('dang-nhap');
  expect(screen.queryByRole('region', { name: 'Token' })).toBeNull();
});
