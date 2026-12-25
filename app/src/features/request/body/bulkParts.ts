import { asLines } from '@/editor/bulk';
import type { PartDoc } from '@/engine/api';
import { blankPart } from '@/state/blank';

/** File viết là `@đường/dẫn`, nhiều file cách nhau bằng dấu phẩy. Chữ có `@` ở đầu viết là `\@`. */
export const partsAsText = asLines<PartDoc>(
  ({ type, value, files }) =>
    type === 'file' ? files.map(writePath).join(', ') || '@' : value.replace(/^(?=\\*@)/, '\\'),
  (value, known) => {
    const { name: _, enabled: __, ...kept } = known ?? blankPart();
    if (value?.startsWith('@')) return { ...kept, type: 'file', files: readPaths(value) };
    return { ...kept, type: 'text', value: (value ?? '').replace(/^\\(?=\\*@)/, '') };
  },
);

const writePath = (path: string) =>
  /^\s|\s$|[",]/.test(path) ? `@"${path.replace(/["\\]/g, '\\$&')}"` : `@${path}`;

const readPaths = (text: string) =>
  [...text.matchAll(/(?:^|,)\s*@?(?:"((?:[^"\\]|\\.)*)"|([^,]*))/g)]
    .map(([, quoted, bare = '']) => quoted?.replace(/\\(.)/g, '$1') ?? bare.trim())
    .filter(Boolean);
