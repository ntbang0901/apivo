import { type Part, type Role, roleIn } from '@/editor/json/roles';

/** What the user wants to find in the body. */
export interface Query {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
  regexp: boolean;
  /** Searches only field names or values of JSON. */
  role?: Role;
}

/** Start and end of each match, in order. */
export interface Found {
  starts: Uint32Array;
  ends: Uint32Array;
  /** There are more matches but enough already. */
  more: boolean;
}

export const MOST_FOUND = 200_000;

const LETTER = '[\\p{L}\\p{N}_]';

/** The browser's error for a badly written expression. */
export function patternOf({ text, matchCase, wholeWord, regexp }: Query): RegExp {
  const source = regexp ? text : text.replace(/[\\^$.*+?()[\]{}|/]/g, '\\$&');
  const flags = matchCase ? 'gm' : 'gim';
  const whole = wholeWord ? `(?<!${LETTER})(?:${source})(?!${LETTER})` : source;
  if (wholeWord || !regexp) return new RegExp(whole, `${flags}u`);
  try {
    return new RegExp(whole, `${flags}u`);
  } catch {
    // Many habitual expressions like `\-` are only right without Unicode mode.
    return new RegExp(whole, flags);
  }
}

/** `parts` are the positions of each field name and value; only needed when `query.role` filters by them. */
export function findAll(text: string, query: Query, most = MOST_FOUND, parts: Part[] = []): Found {
  const starts: number[] = [];
  const ends: number[] = [];
  const pattern = patternOf(query);
  for (let match = pattern.exec(text); match; match = pattern.exec(text)) {
    const end = match.index + match[0].length;
    const { role = 'all' } = query;
    if (match[0]) {
      if (role !== 'all' && roleIn(parts, match.index, end) !== role) continue;
      if (starts.length === most) {
        return { starts: Uint32Array.from(starts), ends: Uint32Array.from(ends), more: true };
      }
      starts.push(match.index);
      ends.push(end);
    } else {
      // Landing in the middle of an emoji, the browser steps back to its start and never moves on.
      pattern.lastIndex = end + ((text.codePointAt(end) ?? 0) > 0xffff ? 2 : 1);
    }
  }
  return { starts: Uint32Array.from(starts), ends: Uint32Array.from(ends), more: false };
}

/** The first match from `at` on, including wrapping to the start. */
export function nearest(starts: Uint32Array, at: number): number {
  let low = 0;
  let high = starts.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((starts[middle] ?? 0) < at) low = middle + 1;
    else high = middle;
  }
  return low === starts.length ? 0 : low;
}
