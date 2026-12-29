import type { CodeLanguage } from '@/editor/languages';
import type { ContentKind } from '@/engine/api';
import { t } from '@/i18n';

/** `raw` of non-text content is its bytes, while `hex` is the bytes of any kind. */
export type Mode = 'pretty' | 'raw' | 'preview' | 'hex' | 'base64';

/** Every view can be chosen in the menu, whatever the content type. */
export const isEncoded = (mode: Mode) => mode === 'hex' || mode === 'base64';

const MEDIA: ContentKind[] = ['image', 'audio', 'video', 'pdf'];
const LAID_OUT: ContentKind[] = ['json', 'xml', 'html', 'javascript', 'css', 'msgpack'];

export const isText = (kind: ContentKind) => kind !== 'binary' && !MEDIA.includes(kind);

/** The text is formatted in the interface, not by the engine. */
export const isBeautified = (kind: ContentKind) => ['html', 'javascript', 'css'].includes(kind);

export const isJson = (kind: ContentKind) => kind === 'json' || kind === 'msgpack';

/** `hasPreview` is when this particular content can be previewed, for example JSON with a table shape. */
export function modesFor(kind: ContentKind, hasPreview = false): Mode[] {
  const modes: Mode[] = [];
  if (LAID_OUT.includes(kind)) modes.push('pretty');
  modes.push('raw');
  if (hasPreview || ['html', 'csv', 'events', ...MEDIA].includes(kind)) modes.push('preview');
  return modes;
}

export function firstMode(kind: ContentKind): Mode {
  if (kind === 'csv' || kind === 'events' || MEDIA.includes(kind)) return 'preview';
  return LAID_OUT.includes(kind) ? 'pretty' : 'raw';
}

/** Names of views not tied to a content type. */
export function modeName(mode: 'raw' | 'hex' | 'base64', kind: ContentKind): string {
  if (mode === 'hex') return 'Hex';
  if (mode === 'base64') return 'Base64';
  return isText(kind) && kind !== 'msgpack' ? t('Raw') : t('Bytes');
}

/** Types users can choose when the app guessed wrong. */
export const CHOICES: ContentKind[] = [
  'json',
  'xml',
  'html',
  'javascript',
  'css',
  'yaml',
  'graphql',
  'csv',
  'msgpack',
  'events',
  'text',
];

export function kindName(kind: ContentKind): string {
  const names: Record<ContentKind, string> = {
    json: 'JSON',
    xml: 'XML',
    html: 'HTML',
    javascript: 'JavaScript',
    css: 'CSS',
    yaml: 'YAML',
    graphql: 'GraphQL',
    csv: 'CSV, TSV',
    msgpack: 'MsgPack',
    events: 'Server-Sent Events',
    text: t('Plain text'),
    image: t('Image'),
    audio: t('Audio'),
    video: t('Video'),
    pdf: 'PDF',
    binary: t('Binary'),
  };
  return names[kind];
}

/** Standard names of common encodings. Rarer ones still read when the server declares them in a header. */
export const CHARSETS = [
  'UTF-8',
  'UTF-16LE',
  'UTF-16BE',
  'windows-1258',
  'windows-1252',
  'Shift_JIS',
  'EUC-JP',
  'GBK',
  'gb18030',
  'Big5',
  'EUC-KR',
  'KOI8-R',
  'windows-1251',
  'windows-1250',
  'ISO-8859-2',
  'windows-874',
];

const LANGUAGES: Partial<Record<ContentKind, CodeLanguage>> = {
  json: 'json',
  msgpack: 'json',
  xml: 'xml',
  html: 'html',
  javascript: 'javascript',
  css: 'css',
  yaml: 'yaml',
  graphql: 'graphql',
};

export const languageOf = (kind: ContentKind): CodeLanguage => LANGUAGES[kind] ?? 'text';
