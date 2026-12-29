import type { ExampleResponse } from '@/engine/api';

export type ResponseLanguage = '' | 'json' | 'xml' | 'html' | 'text';
type Known = Exclude<ResponseLanguage, ''>;

const mimeOf = ({ headers }: Pick<ExampleResponse, 'headers'>): string => {
  const type = headers.find(({ name }) => name.trim().toLowerCase() === 'content-type')?.value;
  return (type ?? '').replace(/;.*$/s, '').trim().toLowerCase();
};

/** The chosen type, else from the header, else from the first character. */
export function languageOf(
  response: Pick<ExampleResponse, 'headers' | 'language' | 'body'>,
): Known {
  const { language, body } = response;
  if (language === 'json' || language === 'xml' || language === 'html' || language === 'text')
    return language;
  const mime = mimeOf(response);
  if (/[/+]json$/.test(mime)) return 'json';
  if (mime === 'text/html') return 'html';
  if (/[/+]xml$/.test(mime)) return 'xml';
  if (mime) return 'text';
  return /^\s*[{[]/.test(body) ? 'json' : 'text';
}

const ENDINGS: Record<string, string> = {
  'image/jpeg': 'jpg',
  'image/svg+xml': 'svg',
  'application/octet-stream': 'bin',
  'application/zip': 'zip',
  'application/pdf': 'pdf',
};

/** File extension for saving the body. */
export function extensionOf(response: Pick<ExampleResponse, 'headers'>): string {
  const mime = mimeOf(response);
  const subtype = /^(?:image|audio|video)\/([a-z0-9]+)$/.exec(mime)?.[1];
  return ENDINGS[mime] ?? subtype ?? 'bin';
}
