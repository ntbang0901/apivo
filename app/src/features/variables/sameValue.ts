import { splitTemplate } from '@/editor/template';
import type { Doc } from '@/engine/api';

/** Những phần không được gửi đi, hoặc chữ trong đó không phải là giá trị. */
const SKIPPED = new Set([
  'kind',
  'name',
  'method',
  'description',
  'tags',
  'examples',
  'savedBodies',
  'scripts',
  'settings',
  'link',
  'type',
  'variables',
]);

function change(value: unknown, work: (text: string) => string, key = ''): unknown {
  // Tên header, tên tham số cũng nằm ở `name`, và cũng không phải là giá trị.
  if (SKIPPED.has(key)) return value;
  if (typeof value === 'string') return work(value);
  if (Array.isArray(value)) return value.map((one) => change(one, work));
  if (!value || typeof value !== 'object') return value;
  return Object.fromEntries(
    Object.entries(value).map(([name, one]) => [name, change(one, work, name)]),
  );
}

/** Số chỗ trong request có đúng đoạn chữ này, không tính bên trong `{{…}}`. */
export function countSame(doc: Doc, text: string): number {
  let count = 0;
  change(doc, (value) => {
    for (const piece of splitTemplate(value)) {
      if (piece.name === undefined) count += piece.text.split(text).length - 1;
    }
    return value;
  });
  return count;
}

export function replaceSame<D extends Doc>(doc: D, text: string, next: string): D {
  const swap = (value: string) =>
    splitTemplate(value)
      .map((piece) => (piece.name === undefined ? piece.text.split(text).join(next) : piece.text))
      .join('');
  return change(doc, swap) as D;
}
