import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';
import { type AuthKind, own, password, placeParam, sameAll, username } from './authTypes';
import { awsv4 } from './oauth/aws';
import { loginRequest, oauth2 } from './oauth/kinds';

const automatic = () => t('Leave empty to let the app generate it');

const isRsa = (auth: AuthDoc) => /^RSA/.test(own(auth, 'signatureMethod', 'HMAC-SHA1'));
const isHmac = (auth: AuthDoc) => /^HS/.test(own(auth, 'algorithm', 'HS256'));

/** The parameter names are exactly those in Postman files, since the engine reads those names. */
export const AUTH_KINDS: AuthKind[] = [
  {
    type: 'bearer',
    name: () => 'Bearer Token',
    about: () => t('Sends the token in the Authorization header.'),
    params: [{ key: 'token', label: () => 'Token', kind: 'secret' }],
  },
  {
    type: 'basic',
    name: () => 'Basic Auth',
    about: () => t('Sends the username and password, Base64-encoded, in the Authorization header.'),
    params: [username, password],
  },
  {
    type: 'apikey',
    name: () => 'API Key',
    about: () => t('Sends a name and value in a header or in the URL.'),
    params: [
      { key: 'key', label: () => t('Name'), placeholder: 'X-API-Key' },
      { key: 'value', label: () => t('Value'), kind: 'secret' },
      placeParam('in', 'header', 'query'),
    ],
  },
  oauth2,
  loginRequest,
  {
    type: 'oauth1',
    name: () => 'OAuth 1.0',
    about: () => t("Signs the request with the app's key and the user's token."),
    params: [
      {
        key: 'signatureMethod',
        label: () => t('Signature method'),
        kind: 'choice',
        initial: 'HMAC-SHA1',
        choices: sameAll(
          'HMAC-SHA1',
          'HMAC-SHA256',
          'HMAC-SHA512',
          'RSA-SHA1',
          'RSA-SHA256',
          'RSA-SHA512',
          'PLAINTEXT',
        ),
      },
      { key: 'consumerKey', label: () => 'Consumer key' },
      {
        key: 'consumerSecret',
        label: () => 'Consumer secret',
        kind: 'secret',
        shown: (auth) => !isRsa(auth),
      },
      { key: 'privateKey', label: () => t('Private key'), kind: 'secretCode', shown: isRsa },
      { key: 'token', label: () => 'Access token', kind: 'secret' },
      {
        key: 'tokenSecret',
        label: () => 'Token secret',
        kind: 'secret',
        shown: (auth) => !isRsa(auth),
      },
      {
        key: 'addParamsToHeader',
        label: () => t('Put the signature in the header instead of the URL or body'),
        kind: 'flag',
      },
      { key: 'callback', label: () => 'Callback URL', advanced: true },
      { key: 'verifier', label: () => 'Verifier', advanced: true },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'version', label: () => t('Version'), advanced: true, placeholder: '1.0' },
      { key: 'realm', label: () => 'Realm', advanced: true },
      {
        key: 'includeBodyHash',
        label: () => t('Sign the body too'),
        kind: 'flag',
        advanced: true,
      },
      {
        key: 'addEmptyParamsToSign',
        label: () => t('Sign empty parameters too'),
        kind: 'flag',
        advanced: true,
      },
      {
        key: 'disableHeaderEncoding',
        label: () => t("Don't encode the values in the header"),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'jwt',
    name: () => 'JWT Bearer',
    about: () => t('Creates and signs a new JWT for every send.'),
    params: [
      {
        key: 'algorithm',
        label: () => t('Algorithm'),
        kind: 'choice',
        initial: 'HS256',
        choices: sameAll(
          'HS256',
          'HS384',
          'HS512',
          'RS256',
          'RS384',
          'RS512',
          'PS256',
          'PS384',
          'PS512',
          'ES256',
          'ES384',
          'ES512',
        ),
      },
      { key: 'secret', label: () => 'Secret', kind: 'secret', shown: isHmac },
      {
        key: 'isSecretBase64Encoded',
        label: () => t('The secret is Base64-encoded'),
        kind: 'flag',
        shown: isHmac,
      },
      {
        key: 'privateKey',
        label: () => t('Private key'),
        kind: 'secretCode',
        shown: (auth) => !isHmac(auth),
      },
      { key: 'payload', label: () => 'Payload', kind: 'code', initial: '{}' },
      placeParam('addTokenTo', 'header', 'queryParam'),
      {
        key: 'headerPrefix',
        label: () => t('Text before the token'),
        initial: 'Bearer',
        advanced: true,
      },
      {
        key: 'queryParamKey',
        label: () => t('Name of the param that carries the token'),
        initial: 'token',
        advanced: true,
        shown: (auth) => auth.addTokenTo === 'queryParam',
      },
      {
        key: 'header',
        label: () => t('JWT header'),
        kind: 'code',
        initial: '{}',
        advanced: true,
      },
    ],
  },
  {
    type: 'digest',
    name: () => 'Digest Auth',
    about: () => t("Answers the server's challenge without sending the password."),
    params: [
      username,
      password,
      { key: 'realm', label: () => 'Realm', advanced: true, hint: automatic },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      {
        key: 'algorithm',
        label: () => t('Algorithm'),
        kind: 'choice',
        initial: 'MD5',
        advanced: true,
        choices: sameAll(
          'MD5',
          'MD5-sess',
          'SHA-256',
          'SHA-256-sess',
          'SHA-512-256',
          'SHA-512-256-sess',
        ),
      },
      { key: 'qop', label: () => 'qop', advanced: true, hint: automatic },
      { key: 'nonceCount', label: () => 'Nonce count', advanced: true, hint: automatic },
      { key: 'clientNonce', label: () => 'Client nonce', advanced: true, hint: automatic },
      { key: 'opaque', label: () => 'Opaque', advanced: true, hint: automatic },
      {
        key: 'disableRetryRequest',
        label: () => t("Don't resend when the server asks for a password"),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  awsv4,
  {
    type: 'hawk',
    name: () => 'Hawk',
    about: () => t('Signs each request with a key shared with the server.'),
    params: [
      { key: 'authId', label: () => 'Hawk ID' },
      { key: 'authKey', label: () => 'Hawk key', kind: 'secret' },
      {
        key: 'algorithm',
        label: () => t('Algorithm'),
        kind: 'choice',
        initial: 'sha256',
        choices: sameAll('sha256', 'sha1'),
      },
      { key: 'user', label: () => t('User'), advanced: true },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
      { key: 'extraData', label: () => 'ext', advanced: true },
      { key: 'app', label: () => 'app', advanced: true },
      { key: 'delegation', label: () => 'dlg', advanced: true },
      {
        key: 'includePayloadHash',
        label: () => t('Sign the body too'),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'ntlm',
    name: () => 'NTLM',
    about: () => t('Signs in to a Windows server.'),
    params: [
      username,
      password,
      { key: 'domain', label: () => 'Domain', advanced: true },
      { key: 'workstation', label: () => t('Workstation name'), advanced: true },
      {
        key: 'disableRetryRequest',
        label: () => t("Don't resend when the server asks for a password"),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'edgegrid',
    name: () => 'Akamai EdgeGrid',
    about: () => t('Signs requests to Akamai APIs.'),
    params: [
      { key: 'accessToken', label: () => 'Access token', kind: 'secret' },
      { key: 'clientToken', label: () => 'Client token', kind: 'secret' },
      { key: 'clientSecret', label: () => 'Client secret', kind: 'secret' },
      { key: 'baseURL', label: () => t('Base URL'), advanced: true },
      { key: 'headersToSign', label: () => t('Headers to sign'), advanced: true },
      { key: 'maxBodySize', label: () => t('Most body bytes to sign'), advanced: true },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
    ],
  },
  {
    type: 'asap',
    name: () => 'ASAP (Atlassian)',
    about: () => t("Signs a short-lived JWT following Atlassian's convention."),
    params: [
      {
        key: 'alg',
        label: () => t('Algorithm'),
        kind: 'choice',
        initial: 'RS256',
        choices: sameAll(
          'RS256',
          'RS384',
          'RS512',
          'PS256',
          'PS384',
          'PS512',
          'ES256',
          'ES384',
          'ES512',
        ),
      },
      { key: 'iss', label: () => 'Issuer' },
      { key: 'aud', label: () => 'Audience' },
      { key: 'kid', label: () => 'Key ID' },
      { key: 'privateKey', label: () => t('Private key'), kind: 'secretCode' },
      { key: 'sub', label: () => 'Subject', advanced: true },
      {
        key: 'claims',
        label: () => t('Extra claims'),
        kind: 'code',
        initial: '{}',
        advanced: true,
      },
      { key: 'exp', label: () => t('Valid'), advanced: true, placeholder: '3600' },
    ],
  },
];

export const NO_AUTH = 'none';

export function authName(auth: AuthDoc | null): string {
  if (!auth || auth.type === NO_AUTH) return t('No auth');
  return AUTH_KINDS.find(({ type }) => type === auth.type)?.name() ?? auth.type;
}
