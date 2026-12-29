import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';
import { type AuthKind, type AuthParam, own, password, placeParam, username } from '../authTypes';

const BROWSER = ['authorization_code_with_pkce', 'authorization_code', 'implicit'];

/** The grant type. Empty means only a pasted token is used. */
export const grantOf = (auth: AuthDoc): string => own(auth, 'grant_type', '').trim();
const uses =
  (...grants: string[]) =>
  (auth: AuthDoc) =>
    grants.includes(grantOf(auth));
const isManaged = (auth: AuthDoc) => grantOf(auth) !== '';
/** Implicit gets the token straight from the sign-in page, so there is no fetch or refresh step. */
const hasTokenStep = (auth: AuthDoc) => isManaged(auth) && grantOf(auth) !== 'implicit';
const isPasted = (auth: AuthDoc) => !isManaged(auth);
const inHeader = (auth: AuthDoc) => own(auth, 'addTokenTo', 'header') === 'header';

/** A fixed port, because many providers require the exact address to be registered. */
export const CALLBACK = 'http://localhost:8017/callback';

export const GRANTS: NonNullable<AuthParam['choices']> = [
  {
    value: 'authorization_code_with_pkce',
    label: () => 'Authorization Code + PKCE',
    about: () => t('Sign in with the browser. Recommended.'),
  },
  {
    value: 'authorization_code',
    label: () => 'Authorization Code',
    about: () => t('Sign in with the browser, for apps with a client secret.'),
  },
  {
    value: 'client_credentials',
    label: () => 'Client Credentials',
    about: () => t("The app's own token, nobody signs in."),
  },
  {
    value: 'password_credentials',
    label: () => 'Password',
    about: () => t('Sends the username and password directly.'),
  },
  {
    value: 'device_code',
    label: () => 'Device Code',
    about: () => t('Enter a short code on a phone or another machine.'),
  },
  {
    value: 'implicit',
    label: () => 'Implicit',
    about: () => t('Legacy, only when the server offers nothing else.'),
  },
  {
    value: '',
    label: () => t('Paste an existing token'),
    about: () => t("The app won't get or refresh tokens."),
  },
];

const disableRetry: AuthParam = {
  key: 'disableRetryRequest',
  label: () => t("Don't get another token when the server answers 401"),
  kind: 'flag',
  advanced: true,
};

const prefix: AuthParam = {
  key: 'headerPrefix',
  label: () => t('Text before the token'),
  initial: 'Bearer',
};

/** The parameter names follow Postman files, so imported collections work as is. */
export const oauth2: AuthKind = {
  type: 'oauth2',
  name: () => 'OAuth 2.0',
  about: () =>
    t('Gets an access token from an authorization server and sends it with the request.'),
  start: ({ accessToken }) =>
    accessToken ? {} : { grant_type: 'authorization_code_with_pkce', redirect_uri: CALLBACK },
  params: [
    {
      key: 'grant_type',
      label: () => t('Grant type'),
      kind: 'choice',
      initial: '',
      choices: GRANTS,
    },
    { key: 'accessToken', label: () => 'Access token', kind: 'secret', shown: isPasted },
    {
      key: 'authUrl',
      label: () => t('Auth URL'),
      placeholder: 'https://login.example.com/authorize',
      shown: uses(...BROWSER),
    },
    {
      key: 'deviceAuthUrl',
      label: () => t('Device authorization URL'),
      placeholder: 'https://login.example.com/device/code',
      shown: uses('device_code'),
    },
    {
      key: 'accessTokenUrl',
      label: () => t('Access token URL'),
      placeholder: 'https://login.example.com/token',
      shown: hasTokenStep,
    },
    { key: 'clientId', label: () => 'Client ID', shown: isManaged },
    {
      key: 'clientSecret',
      label: () => 'Client secret',
      kind: 'secret',
      shown: hasTokenStep,
    },
    { ...username, shown: uses('password_credentials') },
    { ...password, shown: uses('password_credentials') },
    { key: 'scope', label: () => 'Scope', placeholder: 'openid profile', shown: isManaged },
    {
      key: 'redirect_uri',
      label: () => 'Callback URL',
      placeholder: 'http://127.0.0.1/callback',
      hint: () =>
        t(
          "Register exactly this URL in your provider's console. Leave empty to let the app choose a port.",
        ),
      shown: uses(...BROWSER),
    },
    { key: 'tokenName', label: () => t('Token name'), advanced: true, shown: isManaged },
    {
      key: 'client_authentication',
      label: () => t('Client authentication'),
      kind: 'choice',
      initial: 'header',
      choices: [
        { value: 'header', label: () => t('In the Authorization header') },
        { value: 'body', label: () => t('In the body') },
      ],
      advanced: true,
      shown: hasTokenStep,
    },
    { key: 'audience', label: () => 'Audience', advanced: true, shown: isManaged },
    { key: 'resource', label: () => 'Resource', advanced: true, shown: isManaged },
    {
      key: 'state',
      label: () => 'State',
      advanced: true,
      hint: () => t('Leave empty for a random value on each sign-in'),
      shown: uses(...BROWSER),
    },
    {
      key: 'challengeAlgorithm',
      label: () => t('Code challenge method'),
      kind: 'choice',
      initial: 'S256',
      choices: [
        { value: 'S256', label: () => 'S256' },
        { value: 'plain', label: () => 'plain' },
      ],
      advanced: true,
      shown: uses('authorization_code_with_pkce'),
    },
    {
      key: 'code_verifier',
      label: () => 'Code verifier',
      kind: 'secret',
      advanced: true,
      hint: () => t('Leave empty to let the app generate it'),
      shown: uses('authorization_code_with_pkce'),
    },
    {
      key: 'refreshTokenUrl',
      label: () => t('Refresh token URL'),
      advanced: true,
      hint: () => t('Leave empty to use the access token URL'),
      shown: hasTokenStep,
    },
    {
      key: 'useTokenType',
      label: () => t('Token to send'),
      kind: 'choice',
      initial: 'access_token',
      choices: [
        { value: 'access_token', label: () => 'Access token' },
        { value: 'id_token', label: () => 'ID token' },
      ],
      advanced: true,
      shown: isManaged,
    },
    { ...placeParam('addTokenTo', 'header', 'queryParams'), advanced: isManaged },
    { ...prefix, advanced: isManaged, shown: inHeader },
    {
      key: 'autoRefresh',
      label: () => t('Refresh automatically before the token expires'),
      kind: 'flag',
      initial: true,
      advanced: true,
      shown: isManaged,
    },
    { ...disableRetry, shown: isManaged },
    {
      key: 'authRequestParams',
      label: () => t('Extra auth request parameters'),
      kind: 'extras',
      places: ['request_url'],
      advanced: true,
      shown: uses(...BROWSER),
    },
    {
      key: 'tokenRequestParams',
      label: () => t('Extra token request parameters'),
      kind: 'extras',
      places: ['request_body', 'request_url', 'request_header'],
      advanced: true,
      shown: hasTokenStep,
    },
    {
      key: 'refreshRequestParams',
      label: () => t('Extra refresh request parameters'),
      kind: 'extras',
      places: ['request_body', 'request_url', 'request_header'],
      advanced: true,
      shown: hasTokenStep,
    },
  ],
};

/** Sends another request first, then takes the token from its response. */
export const loginRequest: AuthKind = {
  type: 'loginRequest',
  name: () => t('From a login request'),
  about: () =>
    t('The app sends the login request when there is no token, when it expires, or on a 401.'),
  params: [
    { key: 'request', label: () => t('Login request') },
    {
      key: 'source',
      label: () => t('Take the token from'),
      kind: 'choice',
      initial: 'body',
      choices: [
        { value: 'body', label: () => t('JSON body') },
        { value: 'header', label: () => 'Header' },
        { value: 'cookie', label: () => 'Cookie' },
      ],
    },
    { key: 'path', label: () => t('Located at') },
    {
      key: 'lifetime',
      label: () => t('Lifetime'),
      kind: 'choice',
      initial: 'none',
      choices: [
        { value: 'none', label: () => t('Use until the server answers 401') },
        { value: 'minutes', label: () => t('A number of minutes') },
        { value: 'field', label: () => t('From a field in the response') },
      ],
    },
    {
      key: 'minutes',
      label: () => t('Minutes'),
      placeholder: '60',
      shown: ({ lifetime }) => lifetime === 'minutes',
    },
    {
      key: 'expiresPath',
      label: () => t('Expiry field'),
      placeholder: '$.expires_in',
      hint: () => t('Seconds left, or the expiry time'),
      shown: ({ lifetime }) => lifetime === 'field',
    },
    placeParam('addTokenTo', 'header', 'queryParams'),
    { key: 'headerName', label: () => t('Header name'), initial: 'Authorization', shown: inHeader },
    { ...prefix, shown: inHeader },
    {
      key: 'queryName',
      label: () => t('Name of the param that carries the token'),
      initial: 'access_token',
      shown: (auth) => !inHeader(auth),
    },
    disableRetry,
  ],
};
