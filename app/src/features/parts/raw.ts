import type { BodyPreview, HopView, Pair } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';

/** The text the engine puts where a secret was. */
export const MASK = '****';

/** A request sent straight to an HTTP proxy has the full address on its first line, not only the path. */
const goesToProxy = ({ url, connection }: HopView) =>
  url.startsWith('http:') && (connection?.proxy?.startsWith('http://') ?? false);

export const hasSecret = ({ maskedUrl, headers, body, response }: HopView): boolean =>
  maskedUrl !== null ||
  body.masked !== null ||
  headers.some(({ secret }) => secret) ||
  Boolean(response && (response.body.masked !== null || response.headers.some((h) => h.secret)));

/** The request text as on the wire. `open` means the user pressed to see secrets. */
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
  if (text === null) return t('<{size} that is not text>', { size: formatBytes(bytes) });
  const shown = open ? text : (masked ?? text);
  return truncated
    ? `${shown}\n${t('<more, the full body is {size}>', { size: formatBytes(bytes) })}`
    : shown;
}
