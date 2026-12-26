import { expect, it } from 'vitest';
import type { AuthDoc, ProviderView } from '@/engine/api';
import { filled, fillingFrom, hostOf, isDiscovery, PROVIDERS, putBack } from './providers';

const oauth = (more: Record<string, unknown> = {}) =>
  ({ type: 'oauth2', grant_type: 'authorization_code_with_pkce', ...more }) as AuthDoc;
const fillOf = (name: string, answer = '') => {
  const provider = PROVIDERS.find((one) => one.name === name);
  if (!provider) throw new Error(`không có ${name}`);
  return provider.fill(answer);
};

it('dán cả địa chỉ vào chỗ hỏi tên miền thì vẫn ra đúng địa chỉ', () => {
  expect(hostOf(' https://cong-ty.auth0.com/authorize?x=1 ')).toBe('cong-ty.auth0.com');
  expect(fillOf('Auth0', 'https://cong-ty.auth0.com/')).toMatchObject({
    authUrl: 'https://cong-ty.auth0.com/authorize',
    accessTokenUrl: 'https://cong-ty.auth0.com/oauth/token',
  });
  expect(fillOf('Keycloak', 'https://sso.example.com/realms/sach/')).toMatchObject({
    accessTokenUrl: 'https://sso.example.com/realms/sach/protocol/openid-connect/token',
  });
});

it('điền sẵn thì giữ scope và tham số người dùng đã gõ', () => {
  const own = [{ key: 'hd', value: 'example.com', enabled: true, send_as: 'request_url' }];
  const kept = filled(oauth({ scope: 'sach.doc', authRequestParams: own }), fillOf('Google'));
  expect(kept).toMatchObject({ scope: 'sach.doc', authRequestParams: own });
  expect(filled(oauth({ scope: '' }), fillOf('Google')).scope).toBe('openid email profile');
});

it('Client Credentials không xin openid, vì không có người dùng nào', () => {
  const app = filled(oauth({ grant_type: 'client_credentials' }), fillOf('Okta', 'a.okta.com'));
  expect(app.scope).toBeUndefined();
  expect(app.accessTokenUrl).toBe('https://a.okta.com/oauth2/default/v1/token');
});

it('hoàn tác chỉ trả lại những ô vừa điền, chữ gõ sau đó còn nguyên', () => {
  const before = oauth({ authUrl: 'https://cu.example.com' });
  const filling = fillOf('GitHub');
  const later = { ...filled(before, filling), clientId: 'gõ sau' };
  expect(putBack(later, before, Object.keys(filling))).toEqual({ ...before, clientId: 'gõ sau' });
});

it('nhận ra địa chỉ mô tả nhà cung cấp và chỉ lấy scope thông dụng', () => {
  expect(isDiscovery('https://a.example.com/x/.well-known/openid-configuration')).toBe(true);
  expect(isDiscovery('https://a.example.com/.well-known/oauth-authorization-server/x')).toBe(true);
  expect(isDiscovery('https://a.example.com/authorize')).toBe(false);
  const found: ProviderView = {
    authUrl: 'https://a.example.com/a',
    tokenUrl: null,
    deviceUrl: null,
    scopes: ['openid', 'quản.trị', 'email'],
    wantsClientInBody: true,
  };
  expect(fillingFrom(found)).toEqual({
    authUrl: 'https://a.example.com/a',
    client_authentication: 'body',
    scope: 'openid email',
  });
});
