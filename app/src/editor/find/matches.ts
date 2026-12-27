import type { SearchQuery } from '@codemirror/search';
import type { EditorState, Text } from '@codemirror/state';
import { tokens } from '../json/tokens';

export type Role = 'all' | 'keys' | 'values';

interface Part {
  from: number;
  to: number;
  role: Exclude<Role, 'all'>;
}

const read = new WeakMap<Text, Part[]>();

function partsOf(doc: Text): Part[] {
  let parts = read.get(doc);
  if (!parts) {
    const list = tokens(doc.toString()).filter(({ kind }) => kind !== 'note');
    parts = list.flatMap(({ kind, from, to }, index) =>
      /^[{}[\]:,]$/.test(kind)
        ? []
        : [{ from, to, role: list[index + 1]?.kind === ':' ? 'keys' : 'values' } as Part],
    );
    read.set(doc, parts);
  }
  return parts;
}

/** Chỗ khớp nằm trọn trong một tên trường hay một giá trị; vắt qua cả hai thì không thuộc bên nào. */
export function roleAt(doc: Text, from: number, to: number): Exclude<Role, 'all'> | null {
  const parts = partsOf(doc);
  let low = 0;
  let high = parts.length - 1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    const part = parts[middle] as Part;
    if (part.to <= from) low = middle + 1;
    else if (part.from > from) high = middle - 1;
    else return to <= part.to ? part.role : null;
  }
  return null;
}

export interface Hit {
  from: number;
  to: number;
  /** Các nhóm của biểu thức, khi tìm bằng biểu thức. */
  match?: RegExpExecArray;
}

/** Đếm quá số này thì chỉ nói "nhiều hơn", để gõ phím không khựng trên văn bản lớn. */
export const MOST = 9999;

export function hits(state: EditorState, query: SearchQuery, most = MOST): Hit[] {
  const list: Hit[] = [];
  if (!query.valid) return list;
  const cursor = query.getCursor(state) as Iterator<Hit>;
  for (let one = cursor.next(); !one.done && list.length < most; one = cursor.next()) {
    if (one.value.to > one.value.from) list.push(one.value);
  }
  return list;
}

/** Giữ kiểu hoa thường của chữ bị thay; phần sau của camelCase thì để nguyên. */
export function likeCase(old: string, next: string): string {
  const [first] = next;
  if (!old || !first) return next;
  const up = old.toUpperCase();
  const low = old.toLowerCase();
  const rest = next.slice(first.length);
  if (up !== low && old === up && old.length > 1) return next.toUpperCase();
  if (old[0] !== low[0]) return first.toUpperCase() + rest;
  return old[0] !== up[0] ? first.toLowerCase() + rest : next;
}

const ESCAPES: Record<string, string> = { n: '\n', r: '\r', t: '\t', '\\': '\\' };

export function swapFor(state: EditorState, hit: Hit, query: SearchQuery, keep: boolean): string {
  let next = query.replace;
  if (query.regexp) {
    const groups = hit.match;
    next = next
      .replace(/\\([nrt\\])/g, (_, c: string) => ESCAPES[c] ?? c)
      .replace(/\$([$&]|\d+)/g, (all, c: string) => {
        if (c === '$') return '$';
        if (c === '&') return groups?.[0] ?? state.sliceDoc(hit.from, hit.to);
        const at = Number(c);
        return groups && at > 0 && at < groups.length ? (groups[at] ?? '') : all;
      });
  }
  return keep ? likeCase(state.sliceDoc(hit.from, hit.to), next) : next;
}
