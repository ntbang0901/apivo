import type { ContentKind, SendReport } from '@/engine/api';

const ENDINGS: Partial<Record<ContentKind, string>> = {
  json: 'json',
  xml: 'xml',
  html: 'html',
  javascript: 'js',
  css: 'css',
  text: 'txt',
  yaml: 'yaml',
  graphql: 'graphql',
  csv: 'csv',
  msgpack: 'msgpack',
  events: 'txt',
  pdf: 'pdf',
};

/** The suggested file name when saving a response: the server's if it gives one, otherwise from the URL. */
export function fileNameFor({ response, hops }: SendReport): string {
  const given = response?.headers.find(({ name }) => name.toLowerCase() === 'content-disposition');
  const named = fromDisposition(given?.value ?? '');
  if (named) return named;
  const path =
    hops
      .at(-1)
      ?.url.replace(/[?#].*$/, '')
      .replace(/^[a-z]+:\/\/[^/]*/i, '') ?? '';
  const last = path.split('/').findLast(Boolean) ?? 'response';
  if (/\.[a-z0-9]{1,8}$/i.test(last)) return clean(last);
  const subtype = /^(?:image|audio|video)\/([a-z0-9]+)/.exec(response?.mime ?? '')?.[1];
  const ending = subtype ?? (response && ENDINGS[response.language]) ?? 'bin';
  return `${clean(last)}.${ending}`;
}

function fromDisposition(value: string): string | null {
  const encoded = /filename\*\s*=\s*[\w-]+'[^']*'([^;]+)/i.exec(value)?.[1];
  if (encoded) {
    try {
      return clean(decodeURIComponent(encoded.trim()));
    } catch {
      // A malformed name falls back to the plain one below.
    }
  }
  const plain = /filename\s*=\s*("(?:[^"\\]|\\.)*"|[^;]+)/i.exec(value)?.[1]?.trim();
  return plain ? clean(plain.replace(/^"|"$/g, '').replace(/\\(.)/g, '$1')) : null;
}

/** The server does not get to choose the folder, only the name. */
const clean = (name: string) =>
  name.replace(/[/\\:*?"<>|\p{Cc}]+/gu, '_').replace(/^\.+/, '') || 'response';
