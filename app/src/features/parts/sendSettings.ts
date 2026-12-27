import type { SendSettings } from '@/engine/api';
import { t } from '@/i18n';

type Text = () => string;

type KeysOf<T> = {
  [K in keyof SendSettings]-?: SendSettings[K] extends T | null ? K : never;
}[keyof SendSettings];
export type FlagKey = KeysOf<boolean>;
export type NumberKey = KeysOf<number>;

interface Base {
  title: Text;
  hint?: Text;
}

export type SettingRow =
  | (Base & { kind: 'flag'; key: FlagKey })
  | (Base & { kind: 'number'; key: NumberKey; unit?: string })
  | (Base & { kind: 'http' })
  | (Base & { kind: 'urlRules' })
  | (Base & { kind: 'tls' })
  | (Base & { kind: 'ciphers' });

export const TLS_VERSIONS = [
  { value: 'TLSv1', label: 'TLS 1.0' },
  { value: 'TLSv1_1', label: 'TLS 1.1' },
  { value: 'TLSv1_2', label: 'TLS 1.2' },
  { value: 'TLSv1_3', label: 'TLS 1.3' },
];

export const HTTP_VERSIONS = [
  { value: '1.1', label: 'HTTP/1.1' },
  { value: '2', label: 'HTTP/2' },
] as const;

export const URL_RULES = [
  { value: 'new', label: () => t('Mới, như Postman hiện nay') },
  { value: 'old', label: () => t('Cũ, như các bản Postman trước đây') },
] as const;

export const SETTING_GROUPS: { title: Text; rows: SettingRow[] }[] = [
  {
    title: () => t('Kết nối'),
    rows: [
      {
        kind: 'http',
        title: () => t('Phiên bản HTTP'),
        hint: () => t('Tự chọn là để hai bên thỏa thuận lúc bắt tay TLS.'),
      },
      {
        kind: 'number',
        key: 'timeoutMs',
        unit: 'ms',
        title: () => t('Chờ tối đa'),
        hint: () =>
          t(
            'Server im lặng quá chừng này thì dừng. Response đang về đều thì không bị cắt. 0 là chờ mãi.',
          ),
      },
      {
        kind: 'flag',
        key: 'verifyTls',
        title: () => t('Kiểm tra chứng chỉ của server'),
        hint: () => t('Tắt khi thử với server dùng chứng chỉ tự ký.'),
      },
      {
        kind: 'tls',
        title: () => t('Phiên bản TLS được dùng'),
      },
      {
        kind: 'ciphers',
        title: () => t('Bộ mã được dùng'),
        hint: () => t('Tên theo OpenSSL, cách nhau bằng dấu phẩy. Trống là để tự chọn.'),
      },
      {
        kind: 'flag',
        key: 'serverCipherOrder',
        title: () => t('Ưu tiên thứ tự bộ mã của server'),
      },
    ],
  },
  {
    title: () => t('Chuyển hướng'),
    rows: [
      { kind: 'flag', key: 'followRedirects', title: () => t('Tự đi theo chuyển hướng') },
      { kind: 'number', key: 'maxRedirects', title: () => t('Số lần chuyển hướng tối đa') },
      {
        kind: 'flag',
        key: 'keepMethod',
        title: () => t('Giữ nguyên method'),
        hint: () => t('Bình thường POST gặp 301, 302 thì đổi thành GET.'),
      },
      {
        kind: 'flag',
        key: 'keepAuthorization',
        title: () => t('Vẫn gửi header Authorization sang máy chủ khác'),
        hint: () => t('Chỉ bật khi bạn tin máy chủ được chuyển tới.'),
      },
      {
        kind: 'flag',
        key: 'sendReferer',
        title: () => t('Gửi header Referer khi chuyển hướng'),
      },
    ],
  },
  {
    title: () => t('Nội dung'),
    rows: [
      { kind: 'urlRules', title: () => t('Cách mã hóa URL') },
      {
        kind: 'flag',
        key: 'encodeUrl',
        title: () => t('Tự mã hóa ký tự đặc biệt trong URL'),
      },
      {
        kind: 'flag',
        key: 'useCookies',
        title: () => t('Dùng kho cookie'),
        hint: () => t('Gửi cookie đã lưu, và cất cookie mà response đặt.'),
      },
      {
        kind: 'flag',
        key: 'alwaysSendBody',
        title: () => t('Gửi body với mọi method'),
        hint: () => t('Kể cả GET và HEAD, là những method thường không có body.'),
      },
      {
        kind: 'flag',
        key: 'lenientParsing',
        title: () => t('Chấp nhận response viết sai chuẩn HTTP'),
      },
    ],
  },
];

/** Khóa trong file của những dòng có cách sửa riêng. */
const OWN_KEYS = {
  http: 'httpVersion',
  urlRules: 'urlRules',
  tls: 'disabledTls',
  ciphers: 'ciphers',
} as const;

/** Tên của một khóa trong `settings`, như ở khung soạn. */
export function settingTitle(key: string): string | undefined {
  if (key === 'hiddenHeaders') return t('Header tự thêm đã tắt');
  if (key === 'proxy') return t('Proxy');
  const rows = SETTING_GROUPS.flatMap((group) => group.rows);
  return rows.find((row) => ('key' in row ? row.key : OWN_KEYS[row.kind]) === key)?.title();
}
