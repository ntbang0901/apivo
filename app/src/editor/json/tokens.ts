/** `text` is a whole string, `cut` a string missing its closing quote, `quote` a string with odd quotes. */
export type TokenKind =
  'note' | 'text' | 'cut' | 'quote' | 'word' | '{' | '}' | '[' | ']' | ':' | ',';

export interface Token {
  kind: TokenKind;
  text: string;
  from: number;
  to: number;
}

// A bare `{{variable}}` is one word, not two braces.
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

/** Reads JSON the way users type it: accepts comments, `{{variables}}` and even mistakes. */
export function tokens(text: string): Token[] {
  return [...text.matchAll(TOKEN)].flatMap((match) => {
    const [found] = match;
    const kind = kindOf(found);
    const from = match.index;
    return kind ? [{ kind, text: found, from, to: from + found.length }] : [];
  });
}
