import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { beforeEach, expect, test } from 'vitest';
import type { AuthDoc, TokenStatus, TokenView } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { OAuthPanel } from './OAuthPanel';

const EMPTY: TokenStatus = { tokens: [], problem: null, missing: [], listens: true, profile: null };
const token = (more: Partial<TokenView> = {}): TokenView => ({
  id: 't1',
  active: true,
  name: 'Sách',
  from: { type: 'provider', grant: 'client_credentials', host: 'login.example.com' },
  account: null,
  scope: null,
  obtainedAt: Date.now(),
  expiresAt: Date.now() + 3_600_000,
  canRefresh: false,
  hasIdToken: false,
  hasRefreshToken: false,
  ...more,
});

let status: TokenStatus;
let latest: AuthDoc;
let engine: FakeEngine;

function Panel({ start }: { start: AuthDoc }) {
  const [auth, setAuth] = useState(start);
  latest = auth;
  return (
    <>
      <OAuthPanel auth={auth} onChange={setAuth} variables={[]} place={null} />
      <DialogHost />
      <ToastHost />
    </>
  );
}
const draw = (more: Record<string, unknown> = {}) =>
  render(
    <Panel start={{ type: 'oauth2', grant_type: 'client_credentials', ...more } as AuthDoc} />,
  );
const button = (name: string) => screen.findByRole('button', { name });

beforeEach(() => {
  status = EMPTY;
  engine = fakeEngine({
    'token.status': () => status,
    'login.begin': ({ login }) => ({
      id: login,
      state: 'failed',
      step: null,
      until: null,
      notice: null,
      error: 'nhà cung cấp trả lỗi invalid_client',
      token: null,
    }),
    'token.discover': () => ({
      authUrl: 'https://a.example.com/dang-nhap',
      tokenUrl: 'https://a.example.com/token',
      deviceUrl: null,
      scopes: ['openid'],
      wantsClientInBody: false,
    }),
  });
  fillWorld();
});

test('with something missing the get-token button is disabled and says what', async () => {
  status = { ...EMPTY, problem: 'chưa điền Client ID' };
  draw();
  expect(await screen.findByText('Chưa điền Client ID')).toBeVisible();
  expect(await button('Get token')).toBeDisabled();

  status = { ...EMPTY, missing: ['client_id'] };
  act(() => engine.emit({ type: 'valuesChanged', scopes: [] }));
  expect(await screen.findByText(/\{\{client_id\}\} has no value/)).toBeVisible();
});

test('a failed token request shows why under the button', async () => {
  draw();
  const get = await button('Get token');
  await waitFor(() => expect(get).toBeEnabled());
  await userEvent.click(get);
  expect(await screen.findByText('Nhà cung cấp trả lỗi invalid_client')).toBeVisible();
  expect(get).toBeEnabled();

  await userEvent.click(screen.getByRole('combobox', { name: 'Grant type' }));
  await userEvent.click(await screen.findByRole('option', { name: /Password/ }));
  expect(screen.queryByText('Nhà cung cấp trả lỗi invalid_client')).toBeNull();
});

test('with several tokens another can be picked right there', async () => {
  status = { ...EMPTY, tokens: [token(), token({ id: 't2', active: false, name: 'Kho' })] };
  draw();
  await userEvent.click(await button('Other tokens'));
  await userEvent.click(await screen.findByText('Kho'));
  expect(engine.paramsOf('token.use')).toEqual([{ id: 't2' }]);
});

test('a pasted token is set aside when the app fetches, and still there when switching back', async () => {
  draw({ accessToken: '{{token_cũ}}' });
  await userEvent.click(await button('Let the app get tokens'));
  expect(latest.accessToken).toBeUndefined();

  await userEvent.click(screen.getByRole('combobox', { name: 'Grant type' }));
  await userEvent.click(await screen.findByRole('option', { name: /Paste an existing token/ }));
  expect(latest).toEqual({ type: 'oauth2', accessToken: '{{token_cũ}}' });
});

test('an address field still holding the discovery address offers to read it, keeping typed scopes', async () => {
  const address = 'https://a.example.com/.well-known/openid-configuration';
  draw({ grant_type: 'authorization_code_with_pkce', authUrl: address, scope: 'openid sách' });
  await userEvent.click(await button('Read configuration'));
  await waitFor(() => expect(latest.authUrl).toBe('https://a.example.com/dang-nhap'));
  expect(latest).toMatchObject({
    accessTokenUrl: 'https://a.example.com/token',
    scope: 'openid sách',
  });
  expect(engine.paramsOf('token.discover')[0]?.address).toBe(address);
  expect(screen.queryByRole('button', { name: 'Read configuration' })).toBeNull();
});

test('reading a .well-known address fills the fields, and undo restores them', async () => {
  draw({ grant_type: 'authorization_code', authUrl: 'https://cu.example.com' });
  await userEvent.click(await button('Fill in URLs'));
  await userEvent.click(await screen.findByRole('menuitem', { name: /well-known/ }));
  const address = 'https://a.example.com/.well-known/openid-configuration';
  await userEvent.type(await screen.findByRole('textbox', { name: 'Provider URL' }), address);
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(latest.authUrl).toBe('https://a.example.com/dang-nhap'));
  expect(latest).toMatchObject({ accessTokenUrl: 'https://a.example.com/token', scope: 'openid' });
  expect(engine.paramsOf('token.discover')[0]?.address).toBe(address);

  await userEvent.click(await button('Undo'));
  expect(latest.authUrl).toBe('https://cu.example.com');
  expect(latest.accessTokenUrl).toBeUndefined();
});

test('when the engine cannot be reached, pressing cancel says so instead of staying silent', async () => {
  engine = fakeEngine({
    'token.status': () => status,
    'login.begin': () => new Promise<never>(() => {}),
    'login.cancel': () => {
      throw new Error('không liên lạc được với phần ruột của app');
    },
  });
  draw();
  const get = await button('Get token');
  await waitFor(() => expect(get).toBeEnabled());
  await userEvent.click(get);
  await userEvent.click(await button('Cancel'));
  // The error is also announced separately to screen readers, so the text appears twice.
  expect((await screen.findAllByText("Couldn't cancel"))[0]).toBeVisible();
});
