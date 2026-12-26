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

/** Tên file gợi ý khi lưu response: theo server nếu nó đặt, không thì theo URL. */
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
      // Tên viết sai thì dùng tên thường bên dưới.
    }
  }
  const plain = /filename\s*=\s*("(?:[^"\\]|\\.)*"|[^;]+)/i.exec(value)?.[1]?.trim();
  return plain ? clean(plain.replace(/^"|"$/g, '').replace(/\\(.)/g, '$1')) : null;
}

/** Server không được chọn thư mục, chỉ được chọn tên. */
const clean = (name: string) =>
  name.replace(/[/\\:*?"<>|\p{Cc}]+/gu, '_').replace(/^\.+/, '') || 'response';
