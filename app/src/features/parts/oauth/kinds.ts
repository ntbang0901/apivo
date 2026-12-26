import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';
import { type AuthKind, type AuthParam, own, password, placeParam, username } from '../authTypes';

const BROWSER = ['authorization_code_with_pkce', 'authorization_code', 'implicit'];

/** Cách lấy token. Trống nghĩa là chỉ dùng token dán sẵn. */
export const grantOf = (auth: AuthDoc): string => own(auth, 'grant_type', '').trim();
const uses =
  (...grants: string[]) =>
  (auth: AuthDoc) =>
    grants.includes(grantOf(auth));
const isManaged = (auth: AuthDoc) => grantOf(auth) !== '';
/** Implicit nhận token ngay từ trang đăng nhập, nên không có bước lấy hay làm mới nào. */
const hasTokenStep = (auth: AuthDoc) => isManaged(auth) && grantOf(auth) !== 'implicit';
const isPasted = (auth: AuthDoc) => !isManaged(auth);
const inHeader = (auth: AuthDoc) => own(auth, 'addTokenTo', 'header') === 'header';

/** Cổng cố định, vì nhiều nhà cung cấp đòi khai trước đúng địa chỉ. */
export const CALLBACK = 'http://localhost:8017/callback';

export const GRANTS: NonNullable<AuthParam['choices']> = [
  {
    value: 'authorization_code_with_pkce',
    label: () => 'Authorization Code + PKCE',
    about: () => t('Đăng nhập trên trình duyệt. Nên dùng khi có thể.'),
  },
  {
    value: 'authorization_code',
    label: () => 'Authorization Code',
    about: () => t('Đăng nhập trên trình duyệt, cho ứng dụng có client secret.'),
  },
  {
    value: 'client_credentials',
    label: () => 'Client Credentials',
    about: () => t('Token của chính ứng dụng, không cần ai đăng nhập.'),
  },
  {
    value: 'password_credentials',
    label: () => 'Password',
    about: () => t('Gửi thẳng tên đăng nhập và mật khẩu.'),
  },
  {
    value: 'device_code',
    label: () => 'Device Code',
    about: () => t('Nhập một mã ngắn trên điện thoại hoặc máy khác.'),
  },
  {
    value: 'implicit',
    label: () => 'Implicit',
    about: () => t('Kiểu cũ, chỉ dùng khi server không có kiểu nào khác.'),
  },
  {
    value: '',
    label: () => t('Dán token có sẵn'),
    about: () => t('App không tự lấy hay làm mới token.'),
  },
];

const disableRetry: AuthParam = {
  key: 'disableRetryRequest',
  label: () => t('Không lấy token khác khi server trả 401'),
  kind: 'flag',
  advanced: true,
};

const prefix: AuthParam = {
  key: 'headerPrefix',
  label: () => t('Chữ đứng trước token'),
  initial: 'Bearer',
};

/** Tên các tham số theo file Postman, nên collection nhập vào dùng được ngay. */
export const oauth2: AuthKind = {
  type: 'oauth2',
  name: () => 'OAuth 2.0',
  about: () => t('Lấy access token từ máy chủ đăng nhập rồi gửi kèm request.'),
  start: ({ accessToken }) =>
    accessToken ? {} : { grant_type: 'authorization_code_with_pkce', redirect_uri: CALLBACK },
  params: [
    {
      key: 'grant_type',
      label: () => t('Cách lấy token'),
      kind: 'choice',
      initial: '',
      choices: GRANTS,
    },
    { key: 'accessToken', label: () => 'Access token', kind: 'secret', shown: isPasted },
    {
      key: 'authUrl',
      label: () => t('Địa chỉ đăng nhập'),
      placeholder: 'https://login.example.com/authorize',
      shown: uses(...BROWSER),
    },
    {
      key: 'deviceAuthUrl',
      label: () => t('Địa chỉ xin mã thiết bị'),
      placeholder: 'https://login.example.com/device/code',
      shown: uses('device_code'),
    },
    {
      key: 'accessTokenUrl',
      label: () => t('Địa chỉ lấy token'),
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
        t('Khai đúng địa chỉ này ở trang quản lý của nhà cung cấp. Để trống thì app tự chọn cổng.'),
      shown: uses(...BROWSER),
    },
    { key: 'tokenName', label: () => t('Tên token'), advanced: true, shown: isManaged },
    {
      key: 'client_authentication',
      label: () => t('Gửi client secret'),
      kind: 'choice',
      initial: 'header',
      choices: [
        { value: 'header', label: () => t('Trong header Authorization') },
        { value: 'body', label: () => t('Trong body') },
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
      hint: () => t('Để trống thì mỗi lần đăng nhập có một giá trị ngẫu nhiên'),
      shown: uses(...BROWSER),
    },
    {
      key: 'challengeAlgorithm',
      label: () => t('Cách tính challenge'),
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
      hint: () => t('Để trống thì app tự tạo'),
      shown: uses('authorization_code_with_pkce'),
    },
    {
      key: 'refreshTokenUrl',
      label: () => t('Địa chỉ làm mới'),
      advanced: true,
      hint: () => t('Để trống thì dùng địa chỉ lấy token'),
      shown: hasTokenStep,
    },
    {
      key: 'useTokenType',
      label: () => t('Token gửi đi'),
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
      label: () => t('Tự làm mới khi token sắp hết hạn'),
      kind: 'flag',
      initial: true,
      advanced: true,
      shown: isManaged,
    },
    { ...disableRetry, shown: isManaged },
    {
      key: 'authRequestParams',
      label: () => t('Tham số thêm khi mở trang đăng nhập'),
      kind: 'extras',
      places: ['request_url'],
      advanced: true,
      shown: uses(...BROWSER),
    },
    {
      key: 'tokenRequestParams',
      label: () => t('Tham số thêm khi lấy token'),
      kind: 'extras',
      places: ['request_body', 'request_url', 'request_header'],
      advanced: true,
      shown: hasTokenStep,
    },
    {
      key: 'refreshRequestParams',
      label: () => t('Tham số thêm khi làm mới'),
      kind: 'extras',
      places: ['request_body', 'request_url', 'request_header'],
      advanced: true,
      shown: hasTokenStep,
    },
  ],
};

/** Gửi một request khác trước, rồi lấy token trong response của nó. */
export const loginRequest: AuthKind = {
  type: 'loginRequest',
  name: () => t('Lấy từ request đăng nhập'),
  about: () =>
    t('App gửi request đăng nhập khi chưa có token, khi token hết hạn, hoặc gặp mã 401.'),
  params: [
    { key: 'request', label: () => t('Request đăng nhập') },
    {
      key: 'source',
      label: () => t('Lấy token trong'),
      kind: 'choice',
      initial: 'body',
      choices: [
        { value: 'body', label: () => t('Body dạng JSON') },
        { value: 'header', label: () => 'Header' },
        { value: 'cookie', label: () => 'Cookie' },
      ],
    },
    { key: 'path', label: () => t('Nằm ở') },
    {
      key: 'lifetime',
      label: () => t('Thời hạn'),
      kind: 'choice',
      initial: 'none',
      choices: [
        { value: 'none', label: () => t('Dùng tới khi server trả 401') },
        { value: 'minutes', label: () => t('Theo số phút') },
        { value: 'field', label: () => t('Theo một ô trong response') },
      ],
    },
    {
      key: 'minutes',
      label: () => t('Số phút'),
      placeholder: '60',
      shown: ({ lifetime }) => lifetime === 'minutes',
    },
    {
      key: 'expiresPath',
      label: () => t('Ô ghi thời hạn'),
      placeholder: '$.expires_in',
      hint: () => t('Số giây còn lại, hoặc thời điểm hết hạn'),
      shown: ({ lifetime }) => lifetime === 'field',
    },
    placeParam('addTokenTo', 'header', 'queryParams'),
    { key: 'headerName', label: () => t('Tên header'), initial: 'Authorization', shown: inHeader },
    { ...prefix, shown: inHeader },
    {
      key: 'queryName',
      label: () => t('Tên param chứa token'),
      initial: 'access_token',
      shown: (auth) => !inHeader(auth),
    },
    disableRetry,
  ],
};
