import type { SearchQuery } from '@codemirror/search';
import type { EditorState, Text } from '@codemirror/state';
import { type Part, type Role, roleIn, roleParts } from '../json/roles';

export type { Role };

const read = new WeakMap<Text, Part[]>();

export function roleAt(doc: Text, from: number, to: number): Exclude<Role, 'all'> | null {
  let parts = read.get(doc);
  if (!parts) {
    parts = roleParts(doc.toString());
    read.set(doc, parts);
  }
  return roleIn(parts, from, to);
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
