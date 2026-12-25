import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';

type Text = () => string;
type Value = AuthDoc[string];

export interface AuthParam {
  key: string;
  label: Text;
  /** `secret` bị che và được nhắc cất vào kho; `code` là nhiều dòng. */
  kind?: 'text' | 'secret' | 'secretCode' | 'code' | 'choice' | 'flag';
  choices?: readonly { value: string; label: Text }[];
  /** Giá trị dùng khi người dùng chưa đặt, đúng như engine. */
  initial?: Value;
  hint?: Text;
  placeholder?: string;
  /** Hiện trong phần mở rộng, vì hầu hết mọi người không cần đụng tới. */
  advanced?: boolean;
  shown?: (auth: AuthDoc) => boolean;
}

export interface AuthKind {
  type: string;
  name: Text;
  about: Text;
  params: AuthParam[];
}

const same = (value: string) => ({ value, label: () => value });
const sameAll = (...values: string[]) => values.map(same);
const own = (auth: AuthDoc, key: string, initial: string) => String(auth[key] ?? initial);

const username: AuthParam = { key: 'username', label: () => t('Tên đăng nhập') };
const password: AuthParam = { key: 'password', label: () => t('Mật khẩu'), kind: 'secret' };
const automatic = () => t('Để trống thì app tự tạo');

/** Header hay query, với tên giá trị mà từng kiểu xác thực đang dùng. */
const place = (key: string, header: string, query: string): AuthParam => ({
  key,
  label: () => t('Đặt vào'),
  kind: 'choice',
  initial: header,
  choices: [
    { value: header, label: () => 'Header' },
    { value: query, label: () => t('Param của URL') },
  ],
});

const isRsa = (auth: AuthDoc) => /^RSA/.test(own(auth, 'signatureMethod', 'HMAC-SHA1'));
const isHmac = (auth: AuthDoc) => /^HS/.test(own(auth, 'algorithm', 'HS256'));

/** Tên các tham số giống hệt trong file Postman, vì engine đọc theo đúng tên đó. */
export const AUTH_KINDS: AuthKind[] = [
  {
    type: 'bearer',
    name: () => 'Bearer Token',
    about: () => t('Gửi token trong header Authorization.'),
    params: [{ key: 'token', label: () => 'Token', kind: 'secret' }],
  },
  {
    type: 'basic',
    name: () => 'Basic Auth',
    about: () => t('Gửi tên đăng nhập và mật khẩu, mã hóa Base64, trong header Authorization.'),
    params: [username, password],
  },
  {
    type: 'apikey',
    name: () => 'API Key',
    about: () => t('Gửi một cặp tên và giá trị trong header hoặc trong URL.'),
    params: [
      { key: 'key', label: () => t('Tên'), placeholder: 'X-API-Key' },
      { key: 'value', label: () => t('Giá trị'), kind: 'secret' },
      place('in', 'header', 'query'),
    ],
  },
  {
    type: 'oauth2',
    name: () => 'OAuth 2.0',
    about: () => t('Dùng access token đã lấy từ máy chủ đăng nhập.'),
    params: [
      { key: 'accessToken', label: () => 'Access token', kind: 'secret' },
      { key: 'headerPrefix', label: () => t('Chữ đứng trước token'), initial: 'Bearer' },
      place('addTokenTo', 'header', 'queryParams'),
    ],
  },
  {
    type: 'oauth1',
    name: () => 'OAuth 1.0',
    about: () => t('Ký request bằng khóa của ứng dụng và token của người dùng.'),
    params: [
      {
        key: 'signatureMethod',
        label: () => t('Cách ký'),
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
      { key: 'privateKey', label: () => t('Khóa riêng'), kind: 'secretCode', shown: isRsa },
      { key: 'token', label: () => 'Access token', kind: 'secret' },
      {
        key: 'tokenSecret',
        label: () => 'Token secret',
        kind: 'secret',
        shown: (auth) => !isRsa(auth),
      },
      {
        key: 'addParamsToHeader',
        label: () => t('Đặt chữ ký vào header thay vì vào URL hay body'),
        kind: 'flag',
      },
      { key: 'callback', label: () => 'Callback URL', advanced: true },
      { key: 'verifier', label: () => 'Verifier', advanced: true },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'version', label: () => t('Phiên bản'), advanced: true, placeholder: '1.0' },
      { key: 'realm', label: () => 'Realm', advanced: true },
      {
        key: 'includeBodyHash',
        label: () => t('Ký cả body'),
        kind: 'flag',
        advanced: true,
      },
      {
        key: 'addEmptyParamsToSign',
        label: () => t('Ký cả các tham số trống'),
        kind: 'flag',
        advanced: true,
      },
      {
        key: 'disableHeaderEncoding',
        label: () => t('Không mã hóa giá trị trong header'),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'jwt',
    name: () => 'JWT Bearer',
    about: () => t('Tạo và ký một JWT mới cho mỗi lần gửi.'),
    params: [
      {
        key: 'algorithm',
        label: () => t('Thuật toán'),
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
        label: () => t('Secret đang ở dạng Base64'),
        kind: 'flag',
        shown: isHmac,
      },
      {
        key: 'privateKey',
        label: () => t('Khóa riêng'),
        kind: 'secretCode',
        shown: (auth) => !isHmac(auth),
      },
      { key: 'payload', label: () => 'Payload', kind: 'code', initial: '{}' },
      place('addTokenTo', 'header', 'queryParam'),
      {
        key: 'headerPrefix',
        label: () => t('Chữ đứng trước token'),
        initial: 'Bearer',
        advanced: true,
      },
      {
        key: 'queryParamKey',
        label: () => t('Tên param chứa token'),
        initial: 'token',
        advanced: true,
        shown: (auth) => auth.addTokenTo === 'queryParam',
      },
      {
        key: 'header',
        label: () => t('Header của JWT'),
        kind: 'code',
        initial: '{}',
        advanced: true,
      },
    ],
  },
  {
    type: 'digest',
    name: () => 'Digest Auth',
    about: () => t('Trả lời câu hỏi của server mà không gửi mật khẩu đi.'),
    params: [
      username,
      password,
      { key: 'realm', label: () => 'Realm', advanced: true, hint: automatic },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      {
        key: 'algorithm',
        label: () => t('Thuật toán'),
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
        label: () => t('Không tự gửi lại khi server hỏi mật khẩu'),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'awsv4',
    name: () => 'AWS Signature',
    about: () => t('Ký request theo cách của AWS, phiên bản 4.'),
    params: [
      { key: 'accessKey', label: () => 'Access key' },
      { key: 'secretKey', label: () => 'Secret key', kind: 'secret' },
      { key: 'region', label: () => t('Vùng'), placeholder: 'us-east-1' },
      { key: 'service', label: () => t('Dịch vụ'), placeholder: 'execute-api' },
      { key: 'sessionToken', label: () => 'Session token', kind: 'secret' },
      {
        key: 'addAuthDataToQuery',
        label: () => t('Đặt chữ ký vào URL thay vì vào header'),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'hawk',
    name: () => 'Hawk',
    about: () => t('Ký từng request bằng khóa chung với server.'),
    params: [
      { key: 'authId', label: () => 'Hawk ID' },
      { key: 'authKey', label: () => 'Hawk key', kind: 'secret' },
      {
        key: 'algorithm',
        label: () => t('Thuật toán'),
        kind: 'choice',
        initial: 'sha256',
        choices: sameAll('sha256', 'sha1'),
      },
      { key: 'user', label: () => t('Người dùng'), advanced: true },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
      { key: 'extraData', label: () => 'ext', advanced: true },
      { key: 'app', label: () => 'app', advanced: true },
      { key: 'delegation', label: () => 'dlg', advanced: true },
      { key: 'includePayloadHash', label: () => t('Ký cả body'), kind: 'flag', advanced: true },
    ],
  },
  {
    type: 'ntlm',
    name: () => 'NTLM',
    about: () => t('Đăng nhập vào máy chủ Windows.'),
    params: [
      username,
      password,
      { key: 'domain', label: () => 'Domain', advanced: true },
      { key: 'workstation', label: () => t('Tên máy trạm'), advanced: true },
      {
        key: 'disableRetryRequest',
        label: () => t('Không tự gửi lại khi server hỏi mật khẩu'),
        kind: 'flag',
        advanced: true,
      },
    ],
  },
  {
    type: 'edgegrid',
    name: () => 'Akamai EdgeGrid',
    about: () => t('Ký request tới API của Akamai.'),
    params: [
      { key: 'accessToken', label: () => 'Access token', kind: 'secret' },
      { key: 'clientToken', label: () => 'Client token', kind: 'secret' },
      { key: 'clientSecret', label: () => 'Client secret', kind: 'secret' },
      { key: 'baseURL', label: () => t('Địa chỉ gốc'), advanced: true },
      { key: 'headersToSign', label: () => t('Các header cần ký'), advanced: true },
      { key: 'maxBodySize', label: () => t('Số byte tối đa của body khi ký'), advanced: true },
      { key: 'nonce', label: () => 'Nonce', advanced: true, hint: automatic },
      { key: 'timestamp', label: () => 'Timestamp', advanced: true, hint: automatic },
    ],
  },
  {
    type: 'asap',
    name: () => 'ASAP (Atlassian)',
    about: () => t('Ký một JWT ngắn hạn theo quy ước của Atlassian.'),
    params: [
      {
        key: 'alg',
        label: () => t('Thuật toán'),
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
      { key: 'privateKey', label: () => t('Khóa riêng'), kind: 'secretCode' },
      { key: 'sub', label: () => 'Subject', advanced: true },
      { key: 'claims', label: () => t('Claims thêm'), kind: 'code', initial: '{}', advanced: true },
      { key: 'exp', label: () => t('Hiệu lực'), advanced: true, placeholder: '3600' },
    ],
  },
];

export const NO_AUTH = 'none';

export function authName(auth: AuthDoc | null): string {
  if (!auth || auth.type === NO_AUTH) return t('Không xác thực');
  return AUTH_KINDS.find(({ type }) => type === auth.type)?.name() ?? auth.type;
}
