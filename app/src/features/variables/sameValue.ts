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
  'checks',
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

const isWordy = (char: string | undefined) => char !== undefined && /[\p{L}\p{N}_]/u.test(char);

/**
 * Cắt chữ ở từng chỗ giống hệt. Số `1` nằm trong `8181` hay chữ `an` nằm trong `giang` là một phần
 * của giá trị khác, thay vào đó thì hỏng cả giá trị ấy.
 */
function around(value: string, text: string): string[] {
  const parts: string[] = [];
  let from = 0;
  for (let at = value.indexOf(text); at >= 0; at = value.indexOf(text, at + text.length)) {
    const end = at + text.length;
    const isPart =
      (isWordy(text[0]) && isWordy(value[at - 1])) || (isWordy(text.at(-1)) && isWordy(value[end]));
    if (isPart) continue;
    parts.push(value.slice(from, at));
    from = end;
  }
  return [...parts, value.slice(from)];
}

/** Số chỗ trong request có đúng đoạn chữ này, không tính bên trong `{{…}}`. */
export function countSame(doc: Doc, text: string): number {
  let count = 0;
  change(doc, (value) => {
    for (const piece of splitTemplate(value)) {
      if (piece.name === undefined) count += around(piece.text, text).length - 1;
    }
    return value;
  });
  return count;
}

export function replaceSame<D extends Doc>(doc: D, text: string, next: string): D {
  const swap = (value: string) =>
    splitTemplate(value)
      .map((piece) => (piece.name === undefined ? around(piece.text, text).join(next) : piece.text))
      .join('');
  return change(doc, swap) as D;
}
