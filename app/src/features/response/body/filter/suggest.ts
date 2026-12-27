import type { Suggestion } from '@/editor/suggest';
import { below, type Shape } from './shape';

export type FilterLanguage = 'jsonpath' | 'jq' | 'xpath';

/**
 * Tên đứng đầu rồi tới `[*]` hay `[?`, ngoài chuỗi và ngoài hàm, hoặc mở đầu bằng một bước trong
 * ngoặc: jq không có cách viết này, riêng `[0]` thì có nhưng chỉ ra đúng số đó.
 */
const BARE_PATH = /^\s*([\p{L}_][^("|]*\[[*?]|\[([*?']|-?\d+\]))/u;

/** JSONPath bắt đầu bằng `$`, còn lại là jq trừ khi bỏ `$` mà vẫn nhận ra được. */
export const guessLanguage = (text: string): FilterLanguage =>
  /^\s*($|\$)/.test(text) || BARE_PATH.test(text) ? 'jsonpath' : 'jq';

const MOST = 60;
const NAME = /^[\p{L}_][\p{L}\p{N}_]*$/u;

/** Chỗ đang gõ: các nơi có thể đứng, và phần tên đã gõ. */
interface Typing {
  /** `null` khi không biết đang đứng ở đâu, lúc đó gợi ý mọi khóa. */
  bases: string[] | null;
  partial: string;
  /** Thay từ đây tới con trỏ. */
  from: number;
  write: (name: string) => string;
}

/** Khóa có thật trong body, hợp với chỗ con trỏ đang đứng. */
export function suggestionsFor(
  text: string,
  caret: number,
  language: FilterLanguage,
  shape: Shape,
): Suggestion[] {
  const typing = READERS[language](text.slice(0, caret), shape);
  if (!typing) return [];
  const { bases, partial, from, write } = typing;
  const names = new Set((bases ?? Object.keys(shape)).flatMap((base) => shape[base] ?? []));
  const wanted = partial.toLowerCase();
  const rank = (name: string) => (name.toLowerCase().startsWith(wanted) ? 0 : 1);
  return [...names]
    .filter((name) => name !== partial && name.toLowerCase().includes(wanted))
    .toSorted((a, b) => rank(a) - rank(b))
    .slice(0, MOST)
    .map((name) => ({ label: name, from, to: caret, text: write(name) }));
}

const READERS: Record<FilterLanguage, (before: string, shape: Shape) => Typing | null> = {
  jsonpath: readJsonPath,
  jq: readJq,
  xpath: readXPath,
};

function readJsonPath(before: string): Typing | null {
  if (!before.trim()) {
    return { bases: [''], partial: '', from: 0, write: (name) => dotted('$', name) };
  }
  const typed = /(\.\.?|\[(['"]))([^.[\]'"()=<>!&|,@$]*)$/u.exec(before);
  if (!typed) return null;
  const [whole, separator = '', quote, partial = ''] = typed;
  const start = before.length - whole.length;
  const bases = separator === '..' ? null : [jsonPathBase(rooted(before.slice(0, start)))];
  if (quote) {
    const write = (name: string) => `[${quote}${name.replaceAll(quote, `\\${quote}`)}${quote}]`;
    return { bases, partial, from: start, write };
  }
  if (/\s/.test(partial)) return null;
  const write = (name: string) =>
    separator === '..' && NAME.test(name) ? `..${name}` : dotted('', name);
  return { bases, partial, from: start, write };
}

/** Bỏ `$.` ở đầu thì phần ruột vẫn hiểu, nên gợi ý cũng phải hiểu. */
const rooted = (text: string) => (/^\s*[\p{L}_]/u.test(text) ? `$.${text.trimStart()}` : text);

const dotted = (start: string, name: string) =>
  NAME.test(name) ? `${start}.${name}` : `${start}['${name.replaceAll("'", "\\'")}']`;

const PIECE = /(['"])(?:\\.|(?!\1).)*\1|\[\??|./gsu;

/**
 * Nơi mà một đoạn JSONPath trỏ tới. Trong `[?…]` chưa đóng thì `@` là một phần tử của danh sách; đã
 * đóng rồi thì cả cặp ngoặc chỉ là một bước đi qua danh sách.
 */
function jsonPathBase(text: string): string {
  let read = '';
  const open: { at: number; isFilter: boolean }[] = [];
  for (const [piece] of text.matchAll(PIECE)) {
    if (piece.startsWith('[')) open.push({ at: read.length, isFilter: piece === '[?' });
    const closed = piece === ']' ? open.pop() : undefined;
    read = closed?.isFilter ? `${read.slice(0, closed.at)}[*]` : read + piece;
  }
  const filter = open.findLast(({ isFilter }) => isFilter)?.at;
  const at = read.lastIndexOf('@');
  const root = read.lastIndexOf('$');
  if (filter !== undefined && at > Math.max(filter, root)) {
    return follow(`${jsonPathBase(read.slice(0, filter))}/*`, read.slice(at + 1));
  }
  return follow('', read.slice(root + 1));
}

const STEP = /\.\*|\.([\p{L}\p{N}_]+)|\[(['"])(.*?)\2\]|\[[^\]]*\]/gu;

function follow(base: string, chain: string): string {
  let path = base;
  for (const [, name, , quoted] of chain.matchAll(STEP)) {
    path = name || quoted ? below(path, name ?? quoted ?? '') : `${path}/*`;
  }
  return path;
}

function readJq(before: string): Typing | null {
  const typed = /\.([\p{L}\p{N}_]*)$/u.exec(before);
  if (!typed) return null;
  const from = before.length - typed[0].length;
  if (/\.$/.test(before.slice(0, from))) return null;
  const base = jqPath(before.slice(0, from));
  const write = (name: string) => (NAME.test(name) ? `.${name}` : `.[${JSON.stringify(name)}]`);
  return { bases: base === null ? null : [base], partial: typed[1] ?? '', from, write };
}

/** Các hàm chạy phần bên trong cho từng phần tử. */
const PER_ITEM = [
  'map',
  'map_values',
  'any',
  'all',
  'sort_by',
  'group_by',
  'min_by',
  'max_by',
  'unique_by',
];
const TOKEN =
  /\s+|"(?:[^"\\]|\\.)*"|\.\s*"([^"]*)"|\.([\p{L}_][\p{L}\p{N}_]*)|\[\s*"([^"]*)"\s*\]|\[[-\d:\s]*\]|([\p{L}_]\w*)\s*(\()?|./gsu;

/**
 * Đoán chương trình jq đang nói về đâu ở cuối đoạn này. Chỉ hiểu những cách viết hay gặp; gặp thứ khác
 * thì trả về `null`.
 */
function jqPath(text: string): string | null {
  type Place = string | null;
  let input: Place = '';
  let output: Place = '';
  // Một vế mới vừa bắt đầu, nên `.ten` tính từ đầu vào chứ không nối tiếp vế trước.
  let fresh = true;
  const outer: { name: string; input: Place }[] = [];
  const step = (place: Place, name: string) => (place === null ? null : below(place, name));
  const each = (place: Place) => (place === null ? null : `${place}/*`);
  for (const match of text.matchAll(TOKEN)) {
    const [token, spelled, plain, indexed, word, paren] = match;
    const name = spelled ?? plain ?? indexed;
    if (/^\s/.test(token)) continue;
    if (name !== undefined) {
      output = step(fresh ? input : output, name);
      fresh = false;
    } else if (token === '.') {
      output = input;
      fresh = false;
    } else if (/^\[[-\d:\s]*\]$/.test(token)) {
      output = each(output);
    } else if (token === '|') {
      input = output;
      fresh = true;
    } else if ((word && paren) || token === '(' || token === '[' || token === '{') {
      outer.push({ name: word ?? token, input });
      if (word && PER_ITEM.includes(word)) input = each(input);
      fresh = true;
    } else if (token === ')' || token === ']' || token === '}') {
      const frame = outer.pop();
      if (!frame) return null;
      input = frame.input;
      if (/^(select|sort_by|unique_by)$/.test(frame.name)) output = input;
      else if (frame.name !== '(') output = null;
      fresh = false;
    } else if (word) {
      output = null;
      fresh = false;
    } else {
      fresh = true;
    }
  }
  return fresh ? input : output;
}

function readXPath(before: string, shape: Shape): Typing | null {
  const typed = /(\/\/|\/|@|\[|^|[\s(|,])([\p{L}_][\p{L}\p{N}_.:-]*)?$/u.exec(before);
  if (!typed) return null;
  const [, separator = '', partial = ''] = typed;
  const from = before.length - partial.length;
  if (!before) return { bases: [''], partial: '', from: 0, write: (name) => `/${name}` };
  const bases = xpathBases(before.slice(0, from), shape);
  if (separator !== '@') return { bases, partial, from, write: (name) => name };
  // Dấu @ đã gõ rồi, và ở đây chỉ còn thuộc tính là hợp.
  return { bases, partial: `@${partial}`, from: from - 1, write: (name) => name };
}

/** Những nơi mà phần XPath trước tên đang gõ có thể trỏ tới. */
function xpathBases(text: string, shape: Shape): string[] {
  const closed = text.replace(/\[[^[\]]*\]/g, '');
  const steps = (/[^\s(|,[]*$/.exec(closed)?.[0] ?? '').replace(/@$/, '');
  const opened = closed.lastIndexOf('[');
  const isInside = opened >= 0 && !steps.startsWith('/');
  const all = Object.keys(shape);
  let bases = isInside ? xpathBases(`${closed.slice(0, opened)}/`, shape) : [''];
  let anywhere = false;
  for (const name of steps.split('/').slice(steps.startsWith('/') ? 1 : 0, -1)) {
    if (!name) {
      anywhere = true;
      continue;
    }
    const from = anywhere
      ? all.filter((path) => bases.some((base) => path.startsWith(base)))
      : bases;
    anywhere = false;
    bases = from.flatMap((base) =>
      (shape[base] ?? [])
        .filter((child) => !child.startsWith('@') && (name === '*' || child === name))
        .map((child) => below(base, child)),
    );
  }
  return anywhere ? all.filter((path) => bases.some((base) => path.startsWith(base))) : bases;
}
