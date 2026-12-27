import { type Part, type Role, roleIn } from '@/editor/json/roles';

/** Điều người dùng muốn tìm trong body. */
export interface Query {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
  regexp: boolean;
  /** Chỉ tìm trong tên trường hay giá trị của JSON. */
  role?: Role;
}

/** Chỗ bắt đầu và kết thúc của từng kết quả, xếp theo thứ tự. */
export interface Found {
  starts: Uint32Array;
  ends: Uint32Array;
  /** Còn kết quả nữa nhưng đã đủ nhiều. */
  more: boolean;
}

export const MOST_FOUND = 200_000;

const LETTER = '[\\p{L}\\p{N}_]';

/** Báo lỗi của trình duyệt khi biểu thức viết sai. */
export function patternOf({ text, matchCase, wholeWord, regexp }: Query): RegExp {
  const source = regexp ? text : text.replace(/[\\^$.*+?()[\]{}|/]/g, '\\$&');
  const flags = matchCase ? 'gm' : 'gim';
  const whole = wholeWord ? `(?<!${LETTER})(?:${source})(?!${LETTER})` : source;
  if (wholeWord || !regexp) return new RegExp(whole, `${flags}u`);
  try {
    return new RegExp(whole, `${flags}u`);
  } catch {
    // Nhiều biểu thức quen tay như `\-` chỉ đúng khi không xét theo Unicode.
    return new RegExp(whole, flags);
  }
}

/** `parts` là chỗ của từng tên trường, giá trị; chỉ cần khi `query.role` lọc theo chúng. */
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
      // Rơi vào giữa một emoji thì trình duyệt lùi về đầu của nó, và tìm mãi không đi tiếp.
      pattern.lastIndex = end + ((text.codePointAt(end) ?? 0) > 0xffff ? 2 : 1);
    }
  }
  return { starts: Uint32Array.from(starts), ends: Uint32Array.from(ends), more: false };
}

/** Kết quả đầu tiên bắt đầu từ `at` trở đi, tính cả việc quay lại đầu. */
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
