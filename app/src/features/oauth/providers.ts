import type { AuthDoc, ProviderView } from '@/engine/api';
import { grantOf } from '@/features/parts/oauth/kinds';
import { t } from '@/i18n';

/** Những ô mà việc điền sẵn được phép thay. */
export type Filling = Partial<AuthDoc>;

export interface Provider {
  name: string;
  /** Phần riêng của từng công ty phải hỏi người dùng. */
  asks?: { label: () => string; placeholder: string; initial?: string };
  fill: (answer: string) => Filling;
}

const extra = (key: string, value: string) => ({
  key,
  value,
  enabled: true,
  send_as: 'request_url',
});

/** Bỏ phần thừa khi người dùng dán cả địa chỉ vào chỗ chỉ cần tên miền. */
export const hostOf = (text: string): string =>
  text
    .trim()
    .replace(/^https?:\/\//i, '')
    .replace(/\/.*$/, '');

/** Địa chỉ công khai của các nhà cung cấp hay gặp, theo tài liệu của chính họ. */
export const PROVIDERS: Provider[] = [
  {
    name: 'Google',
    fill: () => ({
      authUrl: 'https://accounts.google.com/o/oauth2/v2/auth',
      accessTokenUrl: 'https://oauth2.googleapis.com/token',
      deviceAuthUrl: 'https://oauth2.googleapis.com/device/code',
      scope: 'openid email profile',
      // Thiếu hai tham số này thì Google không đưa refresh token.
      authRequestParams: [extra('access_type', 'offline'), extra('prompt', 'consent')],
    }),
  },
  {
    name: 'GitHub',
    fill: () => ({
      authUrl: 'https://github.com/login/oauth/authorize',
      accessTokenUrl: 'https://github.com/login/oauth/access_token',
      deviceAuthUrl: 'https://github.com/login/device/code',
      scope: 'read:user user:email',
      client_authentication: 'body',
    }),
  },
  {
    name: 'Microsoft Entra',
    asks: { label: () => t('Tenant ID hoặc tên miền'), placeholder: 'common', initial: 'common' },
    fill: (tenant) => {
      const base = `https://login.microsoftonline.com/${tenant.trim()}/oauth2/v2.0`;
      return {
        authUrl: `${base}/authorize`,
        accessTokenUrl: `${base}/token`,
        deviceAuthUrl: `${base}/devicecode`,
        scope: 'openid profile offline_access User.Read',
      };
    },
  },
  {
    name: 'Auth0',
    asks: { label: () => t('Tên miền Auth0'), placeholder: 'cong-ty.auth0.com' },
    fill: (domain) => {
      const base = `https://${hostOf(domain)}`;
      return {
        authUrl: `${base}/authorize`,
        accessTokenUrl: `${base}/oauth/token`,
        deviceAuthUrl: `${base}/oauth/device/code`,
        scope: 'openid profile email offline_access',
      };
    },
  },
  {
    name: 'Okta',
    asks: { label: () => t('Tên miền Okta'), placeholder: 'cong-ty.okta.com' },
    fill: (domain) => {
      const base = `https://${hostOf(domain)}/oauth2/default/v1`;
      return {
        authUrl: `${base}/authorize`,
        accessTokenUrl: `${base}/token`,
        deviceAuthUrl: `${base}/device/authorize`,
        scope: 'openid profile offline_access',
      };
    },
  },
  {
    name: 'Keycloak',
    asks: {
      label: () => t('Địa chỉ của realm'),
      placeholder: 'https://sso.example.com/realms/cong-ty',
    },
    fill: (realm) => {
      const base = `${realm.trim().replace(/\/+$/, '')}/protocol/openid-connect`;
      return {
        authUrl: `${base}/auth`,
        accessTokenUrl: `${base}/token`,
        deviceAuthUrl: `${base}/auth/device`,
        scope: 'openid',
      };
    },
  },
];

/** Địa chỉ mô tả nhà cung cấp theo chuẩn OpenID Connect hoặc OAuth 2.0. */
export const isDiscovery = (text: string): boolean =>
  /\/\.well-known\/(openid-configuration|oauth-authorization-server)\b/.test(text);

export function fillingFrom(found: ProviderView): Filling {
  return {
    ...(found.authUrl ? { authUrl: found.authUrl } : {}),
    ...(found.tokenUrl ? { accessTokenUrl: found.tokenUrl } : {}),
    ...(found.deviceUrl ? { deviceAuthUrl: found.deviceUrl } : {}),
    ...(found.wantsClientInBody ? { client_authentication: 'body' } : {}),
    scope: found.scopes
      .filter((scope) => ['openid', 'profile', 'email', 'offline_access'].includes(scope))
      .join(' '),
  };
}

const isBlank = (value: AuthDoc[string] | undefined) =>
  value === undefined || value === '' || (Array.isArray(value) && !value.length);

/**
 * Đặt các địa chỉ vào `auth`. Scope và tham số người dùng đã điền thì giữ, và token của riêng ứng dụng
 * không có người dùng nào để xin `openid`.
 */
export function filled(auth: AuthDoc, { scope, authRequestParams, ...rest }: Filling): AuthDoc {
  const hasUser = grantOf(auth) !== 'client_credentials';
  return {
    ...auth,
    ...rest,
    ...(scope && hasUser && isBlank(auth.scope) ? { scope } : {}),
    ...(authRequestParams && isBlank(auth.authRequestParams) ? { authRequestParams } : {}),
  } as AuthDoc;
}

/** Trả vài ô của `now` về như trong `before`, các ô sửa sau đó vẫn giữ. */
export function putBack(now: AuthDoc, before: AuthDoc, keys: string[]): AuthDoc {
  const next: AuthDoc = { ...now };
  for (const key of keys) {
    const value = before[key];
    if (value === undefined) delete next[key];
    else next[key] = value;
  }
  return next;
}
