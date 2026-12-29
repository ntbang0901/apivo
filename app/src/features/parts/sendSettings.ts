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
  { value: 'new', label: () => t('Standard') },
  { value: 'old', label: () => t('Legacy') },
] as const;

export const SETTING_GROUPS: { title: Text; rows: SettingRow[] }[] = [
  {
    title: () => t('Connection'),
    rows: [
      {
        kind: 'http',
        title: () => t('HTTP version'),
        hint: () => t('Automatic lets both sides agree during the TLS handshake.'),
      },
      {
        kind: 'number',
        key: 'timeoutMs',
        unit: 'ms',
        title: () => t('Wait at most'),
        hint: () =>
          t(
            'Stops when the server stays silent this long. A response that keeps arriving is not cut. 0 waits forever.',
          ),
      },
      {
        kind: 'flag',
        key: 'verifyTls',
        title: () => t("Verify the server's certificate"),
        hint: () => t('Turn off when testing a server with a self-signed certificate.'),
      },
      {
        kind: 'tls',
        title: () => t('Allowed TLS versions'),
      },
      {
        kind: 'ciphers',
        title: () => t('Allowed ciphers'),
        hint: () => t('OpenSSL names, separated by commas. Leave empty to choose automatically.'),
      },
      {
        kind: 'flag',
        key: 'serverCipherOrder',
        title: () => t("Prefer the server's cipher order"),
      },
    ],
  },
  {
    title: () => t('Redirects'),
    rows: [
      { kind: 'flag', key: 'followRedirects', title: () => t('Follow redirects') },
      { kind: 'number', key: 'maxRedirects', title: () => t('Most redirects to follow') },
      {
        kind: 'flag',
        key: 'keepMethod',
        title: () => t('Keep the method'),
        hint: () => t('Normally a POST that gets a 301 or 302 becomes a GET.'),
      },
      {
        kind: 'flag',
        key: 'keepAuthorization',
        title: () => t('Keep sending the Authorization header to another host'),
        hint: () => t("Turn on only when you trust the host you're redirected to."),
      },
      {
        kind: 'flag',
        key: 'sendReferer',
        title: () => t('Send the Referer header on redirects'),
      },
    ],
  },
  {
    title: () => t('Content'),
    rows: [
      {
        kind: 'urlRules',
        title: () => t('URL encoding rules'),
        hint: () =>
          t(
            'Legacy also encodes characters such as ( ) * and |, and drops spaces at the end of the URL.',
          ),
      },
      {
        kind: 'flag',
        key: 'encodeUrl',
        title: () => t('Encode special characters in the URL'),
      },
      {
        kind: 'flag',
        key: 'useCookies',
        title: () => t('Use the cookie jar'),
        hint: () => t('Sends stored cookies and stores the ones the response sets.'),
      },
      {
        kind: 'flag',
        key: 'alwaysSendBody',
        title: () => t('Send a body with every method'),
        hint: () => t('Including GET and HEAD, which usually have none.'),
      },
      {
        kind: 'flag',
        key: 'lenientParsing',
        title: () => t('Accept responses that break the HTTP standard'),
      },
    ],
  },
];

/** File keys of the rows with their own editor. */
const OWN_KEYS = {
  http: 'httpVersion',
  urlRules: 'urlRules',
  tls: 'disabledTls',
  ciphers: 'ciphers',
} as const;

/** The name of a key in `settings`, as in the editor. */
export function settingTitle(key: string): string | undefined {
  if (key === 'hiddenHeaders') return t('Auto headers turned off');
  if (key === 'proxy') return t('Proxy');
  const rows = SETTING_GROUPS.flatMap((group) => group.rows);
  return rows.find((row) => ('key' in row ? row.key : OWN_KEYS[row.kind]) === key)?.title();
}
