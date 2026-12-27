/** `text` là chuỗi trọn vẹn, `cut` là chuỗi thiếu nháy đóng, `quote` là chuỗi dùng nháy lạ. */
export type TokenKind =
  'note' | 'text' | 'cut' | 'quote' | 'word' | '{' | '}' | '[' | ']' | ':' | ',';

export interface Token {
  kind: TokenKind;
  text: string;
  from: number;
  to: number;
}

// `{{biến}}` đứng trần là một từ, không phải hai ngoặc nhọn.
const TOKEN =
  /\s+|\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|"(?:[^"\\\n]|\\.)*"?|[“”„‟][^“”„‟\n]*[“”„‟]?|'(?:[^'\\\n]|\\.)*'?|[{}[\]:,](?<!\{(?=\{[^{}"\n]*\}\}))|(?:\{\{[^{}"\n]*\}\}|[^\s{}[\]:,"'“”„‟/]|\/(?![/*]))+|[\s\S]/g;

const ENDS_ESCAPED = /(?:^|[^\\])(?:\\\\)*\\"$/;

function kindOf(text: string): TokenKind | null {
  if (/^\s/.test(text)) return null;
  if (/^\/[/*]/.test(text)) return 'note';
  if (text[0] === '"') {
    const whole = text.length > 1 && text.endsWith('"') && !ENDS_ESCAPED.test(text.slice(1));
    return whole ? 'text' : 'cut';
  }
  if (/^[“”„‟']/.test(text)) return 'quote';
  return /^[{}[\]:,]$/.test(text) ? (text as TokenKind) : 'word';
}

/** Đọc JSON như người dùng gõ: chấp nhận ghi chú, `{{biến}}` và cả chữ viết sai. */
export function tokens(text: string): Token[] {
  return [...text.matchAll(TOKEN)].flatMap((match) => {
    const [found] = match;
    const kind = kindOf(found);
    const from = match.index;
    return kind ? [{ kind, text: found, from, to: from + found.length }] : [];
  });
}
