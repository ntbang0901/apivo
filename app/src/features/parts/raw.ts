import type { BodyPreview, HopView, Pair } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';

/** Chữ mà phần ruột đặt vào chỗ của bí mật. */
export const MASK = '****';

/** Request gửi thẳng cho proxy HTTP thì dòng đầu mang cả địa chỉ, không chỉ đường dẫn. */
const goesToProxy = ({ url, connection }: HopView) =>
  url.startsWith('http:') && (connection?.proxy?.startsWith('http://') ?? false);

export const hasSecret = ({ maskedUrl, headers, body, response }: HopView): boolean =>
  maskedUrl !== null ||
  body.masked !== null ||
  headers.some(({ secret }) => secret) ||
  Boolean(response && (response.body.masked !== null || response.headers.some((h) => h.secret)));

/** Chữ của request như trên đường truyền. `open` là người dùng đã bấm xem bí mật. */
export function rawRequest(hop: HopView, open: boolean): string {
  const { method, version, headers, body } = hop;
  const url = open ? hop.url : (hop.maskedUrl ?? hop.url);
  const [, scheme = '', host = '', path = ''] = /^(\w+):\/\/([^/?#]*)([^#]*)/.exec(url) ?? [];
  const target = path.startsWith('/') ? path : `/${path}`;
  const first =
    version === 'HTTP/2'
      ? [
          `:method: ${method}`,
          `:scheme: ${scheme}`,
          `:authority: ${host.replace(/^.*@/, '')}`,
          `:path: ${target}`,
        ]
      : [`${method} ${goesToProxy(hop) ? url.replace(/#.*$/, '') : target} ${version}`];
  return message(first, headers, body, open);
}

export function rawResponse({ response }: HopView, open: boolean): string {
  if (!response) return '';
  const { version, status, reason, headers, body } = response;
  const first = version === 'HTTP/2' ? `:status: ${status}` : `${version} ${status} ${reason}`;
  return message([first.trimEnd()], headers, body, open);
}

function message(first: string[], headers: Pair[], body: BodyPreview, open: boolean): string {
  const lines = headers.map(
    ({ name, value, secret }) => `${name}: ${secret && !open ? MASK : value}`,
  );
  return [...first, ...lines, '', bodyText(body, open)].join('\n');
}

function bodyText({ text, masked, bytes, truncated }: BodyPreview, open: boolean): string {
  if (!bytes) return '';
  if (text === null) return t('<{size} không phải là chữ>', { size: formatBytes(bytes) });
  const shown = open ? text : (masked ?? text);
  return truncated
    ? `${shown}\n${t('<còn nữa, cả body nặng {size}>', { size: formatBytes(bytes) })}`
    : shown;
}
