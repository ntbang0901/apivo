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
  /** Chữ gây lỗi, hoặc dấu còn thiếu. */
  what?: string;
  /** Chỗ nên chỉ số dòng, khi khác `from`. */
  line?: number;
  /** Chỉ có khi chắc chắn người gõ muốn gì. */
  fix?: Fix;
}

const ATOM = /^(?:true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)$/;
/** Chữ quen chép từ code của ngôn ngữ khác. */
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

class Found {
  constructor(readonly wrong: Wrong) {}
}

/** Chỗ sai đầu tiên, hay `null`. Ghi chú và `{{biến}}` đứng trần đều được nhận. */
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
    return fail(last, 'unclosed', insert(end.to, tail.join('')), { what: last.kind });
  };
  const literal = (token: Token, isKey = false) => {
    const { from, to } = token;
    if (token.kind === 'cut') {
      const stop = token.text.trimEnd().replace(/[,}\]]+$/, '');
      fail(token, 'string', insert(from + stop.length, '"'));
    }
    if (token.kind === 'quote') {
      const inside = token.text.slice(1).replace(/[“”„‟']$/, '');
      fail(token, 'quote', { from, to, insert: JSON.stringify(inside) });
    }
    if (token.kind !== 'word' || VARIABLE.test(token.text)) return;
    if (isKey) fail(token, 'key', { from, to, insert: `"${token.text}"` });
    if (ATOM.test(token.text)) return;
    const meant = Object.hasOwn(WORDS, token.text) ? WORDS[token.text] : undefined;
    fail(
      token,
      'word',
      { from, to, insert: meant ?? JSON.stringify(token.text) },
      {
        what: token.text,
      },
    );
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
        if (colon.kind === 'end') fail(key, 'colon', insert(key.to, ':'));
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
        fail(next, 'comma', insert(before.to, ','), { line: before.to });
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
    throw thrown;
  }
}

/** Con trỏ còn đang ở chỗ gõ dở, nên chưa phải lỗi. */
export function isUnfinished(text: string, head: number, wrong: Wrong): boolean {
  const { why, from, to } = wrong;
  if (why === 'extra') return head >= to && !text.slice(to, head).trim();
  if (why === 'value' || why === 'name') return head <= from && !text.slice(head, from).trim();
  // Đang gõ trong chính chữ đó, hoặc vừa sang dòng gõ tiếp phần tử sau.
  return head >= from && head <= to;
}
