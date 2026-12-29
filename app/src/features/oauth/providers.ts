import type { AuthDoc, ProviderView } from '@/engine/api';
import { grantOf } from '@/features/parts/oauth/kinds';
import { t } from '@/i18n';

/** The fields prefilling may replace. */
export type Filling = Partial<AuthDoc>;

export interface Provider {
  name: string;
  /** Each company's own part has to be asked of the user. */
  asks?: { label: () => string; placeholder: string; initial?: string };
  fill: (answer: string) => Filling;
}

const extra = (key: string, value: string) => ({
  key,
  value,
  enabled: true,
  send_as: 'request_url',
});

/** Drops the excess when the user pastes a whole address where only a domain is needed. */
export const hostOf = (text: string): string =>
  text
    .trim()
    .replace(/^https?:\/\//i, '')
    .replace(/\/.*$/, '');

/** Public addresses of common providers, from their own documentation. */
export const PROVIDERS: Provider[] = [
  {
    name: 'Google',
    fill: () => ({
      authUrl: 'https://accounts.google.com/o/oauth2/v2/auth',
      accessTokenUrl: 'https://oauth2.googleapis.com/token',
      deviceAuthUrl: 'https://oauth2.googleapis.com/device/code',
      scope: 'openid email profile',
      // Without these two parameters Google gives no refresh token.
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
    asks: { label: () => t('Tenant ID or domain'), placeholder: 'common', initial: 'common' },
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
    asks: { label: () => t('Auth0 domain'), placeholder: 'cong-ty.auth0.com' },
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
    asks: { label: () => t('Okta domain'), placeholder: 'cong-ty.okta.com' },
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
      label: () => t('Realm address'),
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

/** The provider discovery address of OpenID Connect or OAuth 2.0. */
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
 * Puts the addresses into `auth`. Scopes and parameters the user filled are kept, and an app's own token has
 * no user to ask `openid` for.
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

/** Puts some fields of `now` back to what they were in `before`, keeping fields edited since. */
export function putBack(now: AuthDoc, before: AuthDoc, keys: string[]): AuthDoc {
  const next: AuthDoc = { ...now };
  for (const key of keys) {
    const value = before[key];
    if (value === undefined) delete next[key];
    else next[key] = value;
  }
  return next;
}
