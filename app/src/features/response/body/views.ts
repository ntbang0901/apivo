import type { CodeLanguage } from '@/editor/languages';
import type { ContentKind } from '@/engine/api';

/** `page` là trang HTML được dựng lên, `media` là ảnh, tiếng, phim, PDF. */
export type ViewMode = 'pretty' | 'raw' | 'page' | 'media';

export const isMedia = (kind: ContentKind) =>
  ['image', 'audio', 'video', 'pdf', 'binary'].includes(kind);

/** Các cách xem một loại nội dung. Cách đầu tiên là mặc định. */
export function viewsFor(kind: ContentKind): ViewMode[] {
  if (kind === 'json') return ['pretty', 'raw'];
  if (kind === 'html') return ['raw', 'page'];
  return isMedia(kind) ? ['media'] : ['raw'];
}

const LANGUAGES: Partial<Record<ContentKind, CodeLanguage>> = {
  json: 'json',
  xml: 'xml',
  html: 'html',
  javascript: 'javascript',
  css: 'css',
};

export const languageOf = (kind: ContentKind): CodeLanguage => LANGUAGES[kind] ?? 'text';
