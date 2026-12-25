import type { Extension } from '@codemirror/state';

export type CodeLanguage =
  'json' | 'xml' | 'html' | 'javascript' | 'css' | 'graphql' | 'markdown' | 'yaml' | 'sql' | 'text';

/** Mỗi ngôn ngữ chỉ được tải khi có người dùng tới. */
const LOADERS: Record<CodeLanguage, () => Promise<Extension>> = {
  json: async () => (await import('@codemirror/lang-json')).json(),
  xml: async () => (await import('@codemirror/lang-xml')).xml(),
  html: async () => (await import('@codemirror/lang-html')).html(),
  javascript: async () => (await import('@codemirror/lang-javascript')).javascript(),
  css: async () => (await import('@codemirror/lang-css')).css(),
  graphql: async () => (await import('cm6-graphql')).graphql(),
  markdown: async () => (await import('@codemirror/lang-markdown')).markdown(),
  yaml: async () => (await import('@codemirror/lang-yaml')).yaml(),
  sql: async () => (await import('@codemirror/lang-sql')).sql(),
  text: async () => [],
};

const loaded = new Map<CodeLanguage, Extension>([['text', []]]);

/** Có ngay nếu đã tải, để khung soạn mở lần sau không nháy từ chữ trơn sang chữ màu. */
export const readyLanguage = (language: CodeLanguage) => loaded.get(language);

export async function loadLanguage(language: CodeLanguage): Promise<Extension> {
  const extension = loaded.get(language) ?? (await LOADERS[language]());
  loaded.set(language, extension);
  return extension;
}
