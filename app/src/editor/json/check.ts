import { type Token, tokens } from './tokens';

export type Why =
  | 'unclosed'
  | 'string'
  | 'quote'
  | 'key'
  | 'word'
  | 'value'
  | 'name'
  | 'colon'
  | 'comma'
  | 'extra'
  | 'wrong'
  | 'escape'
  | 'after';

export interface Fix {
  from: number;
  to: number;
  insert: string;
}

export interface Wrong {
  from: number;
  to: number;
  why: Why;
  /** The offending text, or the missing sign. */
  what?: string;
  /** Where the line number should point, when it differs from `from`. */
  line?: number;
  /** Only present when it is certain what the typist meant. */
  fix?: Fix;
}

const ATOM = /^(?:true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)$/;
/** A familiar word copied from another language's code. */
const WORDS: Record<string, string> = {
  True: 'true',
  False: 'false',
  TRUE: 'true',
  FALSE: 'false',
  None: 'null',
  NULL: 'null',
  undefined: 'null',
  NaN: 'null',
};
const VARIABLE = /\{\{[^{}]*\}\}/;

/** Inside a string: a backslash that starts no JSON escape, or a literal tab. */
const RAW = /\\(?:["\\/bfnrt]|u[\da-fA-F]{4})|(\\|\t)/g;
/** Nobody types deeper than this by hand, and reading on would overflow the stack. */
const DEEPEST = 1000;

/**
 * Puts it back in straight quotes without touching the `
 * `, `\u…` escapes already written inside.
 */
export const straight = (inside: string): string =>
  `"${inside.replace(/\\.|"/g, (one) => (one === '"' ? '\\"' : one === "\\'" ? "'" : one))}"`;

class TooDeep extends Error {}

class Found {
  constructor(readonly wrong: Wrong) {}
}

/** The first error, or `null`. Comments and bare `{{variables}}` are accepted. */
export function check(text: string): Wrong | null {
  const list = tokens(text).filter(({ kind }) => kind !== 'note');
  if (!list.length) return null;
  let at = 0;
  const open: Token[] = [];
  const end = { kind: 'end' as const, text: '', from: text.trimEnd().length, to: 0 };
  end.to = end.from;
  const peek = (): Token | typeof end => list[at] ?? end;
  const fail = (token: Token | typeof end, why: Why, fix?: Fix, more?: Partial<Wrong>): never => {
    const { from, to } = token;
    throw new Found({ from, to, why, ...more, ...(fix && { fix }) });
  };
  const insert = (where: number, piece: string): Fix => ({ from: where, to: where, insert: piece });
  const starts = ({ kind }: { kind: string }) =>
    ['text', 'cut', 'quote', 'word', '{', '['].includes(kind);
  const unclosed = (): never => {
    const last = open.at(-1) as Token;
    const tail = open.map(({ kind }) => (kind === '{' ? '}' : ']')).reverse();
    const before = list.at(-1) as Token;
    const isCut = before.kind === ':' || (before.kind === ',' && text.slice(before.to).trim());
    // A final comma that closes right after is a trailing comma; after a colon a value is still missing.
    const from = before.kind === ',' ? before.from : end.to;
    const fix = isCut ? undefined : { from, to: end.to, insert: tail.join('') };
    return fail(last, 'unclosed', fix, { what: last.kind });
  };
  /**
   * An unquoted word standing as a value: everything to the end of the line is one string, if nothing is
   * ambiguous.
   */
  const wordFix = (token: Token): Fix | undefined => {
    const { from, to } = token;
    const meant = Object.hasOwn(WORDS, token.text) ? WORDS[token.text] : undefined;
    if (meant) return { from, to, insert: meant };
    let last = token;
    for (let next = at; list[next]?.kind === 'word'; next += 1) {
      const after = list[next] as Token;
      if (text.slice(last.to, after.from).includes('\n')) break;
      last = after;
    }
    const isAlone = last === token || open.at(-1)?.kind === '{';
    const isEnded = [',', '}', ']', undefined].includes(list[list.indexOf(last, at - 1) + 1]?.kind);
    if (!isAlone || !isEnded) return undefined;
    return { from, to: last.to, insert: JSON.stringify(text.slice(from, last.to)) };
  };
  const literal = (token: Token, isKey = false) => {
    const { from, to } = token;
    if (token.kind === 'cut') {
      const stop = token.text.trimEnd().replace(/[,}\]]+$/, '');
      fail(token, 'string', insert(from + stop.length, '"'));
    }
    if (token.kind === 'quote') {
      const inside = token.text.slice(1).replace(/[“”„‟']$/, '');
      fail(token, 'quote', { from, to, insert: straight(inside) });
    }
    if (token.kind === 'text' && /[\\\t]/.test(token.text)) {
      for (const { 0: found, 1: raw, index } of token.text.matchAll(RAW)) {
        if (!raw) continue;
        const piece = { from: from + index, to: from + index + found.length };
        const written = raw === '\t' ? '\\t' : '\\\\';
        throw new Found({ ...piece, why: 'escape', what: raw, fix: { ...piece, insert: written } });
      }
    }
    if (token.kind !== 'word' || VARIABLE.test(token.text)) return;
    if (isKey) fail(token, 'key', { from, to, insert: `"${token.text}"` });
    if (ATOM.test(token.text)) return;
    fail(token, 'word', wordFix(token), { what: token.text });
  };
  const value = (): void => {
    const token = peek();
    if (token.kind === 'end') {
      if (open.length) unclosed();
      fail(token, 'value');
    }
    if (!starts(token)) fail(token, 'value');
    const first = token as Token;
    at += 1;
    if (first.kind !== '{' && first.kind !== '[') {
      literal(first);
      return;
    }
    open.push(first);
    if (open.length > DEEPEST) throw new TooDeep();
    const close = first.kind === '{' ? '}' : ']';
    if (peek().kind === close) {
      at += 1;
      open.pop();
      return;
    }
    for (;;) {
      if (first.kind === '{') {
        const key = peek();
        if (key.kind === 'end') unclosed();
        if (!['text', 'cut', 'quote', 'word'].includes(key.kind)) fail(key, 'name');
        at += 1;
        literal(key as Token, true);
        const colon = peek();
        if (colon.kind === 'end') fail(key, 'colon');
        if (colon.kind !== ':') {
          fail(colon, 'colon', starts(colon) ? insert(key.to, ':') : undefined);
        }
        at += 1;
      }
      value();
      const next = peek();
      if (next.kind === 'end') unclosed();
      if (next.kind === ',') {
        at += 1;
        if (peek().kind === close) {
          fail(next, 'extra', { from: next.from, to: next.to, insert: '' });
        }
        continue;
      }
      if (next.kind === close) {
        at += 1;
        open.pop();
        return;
      }
      if (starts(next)) {
        const before = list[at - 1] as Token;
        // In an object what follows a comma has to be a field name, otherwise the guess is wrong.
        const isNext = first.kind === '[' || list[at + 1]?.kind === ':';
        const fix = isNext ? insert(before.to, ',') : undefined;
        fail(next, 'comma', fix, { line: before.to });
      }
      fail(next, 'wrong', undefined, { what: close });
    }
  };
  try {
    value();
    if (at < list.length) fail(peek(), 'after');
    return null;
  } catch (thrown) {
    if (thrown instanceof Found) return thrown.wrong;
    if (thrown instanceof TooDeep) return null;
    throw thrown;
  }
}

/** The cursor is still where typing is unfinished, so it is not an error yet. */
export function isUnfinished(text: string, head: number, wrong: Wrong): boolean {
  const { why, from, to } = wrong;
  if (why === 'extra') return head >= to && !text.slice(to, head).trim();
  if (why === 'value' || why === 'name') return head <= from && !text.slice(head, from).trim();
  // Typing inside that very word, or just moved to the next line to type the next item.
  return head >= from && head <= to;
}
