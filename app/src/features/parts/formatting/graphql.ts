import { EngineError } from '@/engine/client';
import { t } from '@/i18n';

/** Biến `{{…}}`, ghi chú, chuỗi, số và tên đi nguyên khối; ký tự còn lại đứng một mình. */
const TOKEN =
  /\{\{[^{}\n]*\}\}|#[^\n]*|"""(?:\\"""|[\s\S])*?"""|"(?:\\.|[^"\\\n])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|[A-Za-z_]\w*|\.\.\.|\S/g;
const WORD = /^(?:[A-Za-z_]|-?\d|\{\{)/;
const PUNCTUATION = /^[!$&():=@[\]{|},]$|^\.\.\.$/;
const CLOSERS: Record<string, string> = { '}': '{', ')': '(', ']': '[' };

/** `fields` là khối trường, mỗi trường một dòng. `{` nằm trong tham số là một giá trị. */
type Level = { open: string; fields: boolean };

interface Token {
  text: string;
  /** Khoảng trắng người dùng đặt trước nó. */
  gap: string;
}

/** Chỉ đổi khoảng trắng. Ngoặc hay chuỗi không đóng thì ném lỗi kèm dòng và cột. */
export function prettyGraphql(source: string, indent: string): string {
  const open: Level[] = [];
  let out = '';
  let previous: Token | undefined;
  let beforePrevious = '';
  let end = 0;
  for (const match of source.matchAll(TOKEN)) {
    const [text] = match;
    const token = { text, gap: source.slice(end, match.index) };
    end = match.index + text.length;
    if (text === '"') throw broken(source, match.index);
    const inside = open.at(-1);
    if (CLOSERS[text] && open.pop()?.open !== CLOSERS[text]) throw broken(source, match.index);
    if (previous) out += between(previous, token, inside, beforePrevious, open.length, indent);
    out += text;
    if (text === '{') open.push({ open: text, fields: !inside || inside.fields });
    else if (text === '(' || text === '[') open.push({ open: text, fields: false });
    beforePrevious = previous?.text ?? '';
    previous = token;
  }
  if (open.length) throw broken(source, source.length);
  return source.endsWith('\n') ? `${out}\n` : out;
}

function between(
  previous: Token,
  { text, gap }: Token,
  inside: Level | undefined,
  beforePrevious: string,
  depth: number,
  indent: string,
): string {
  const last = previous.text;
  const newLine = `\n${indent.repeat(depth)}`;
  const hadBreak = gap.includes('\n');
  const hadBlank = /\n[^\S\n]*\n/.test(gap);
  if (last.startsWith('#')) return hadBlank ? `\n${newLine}` : newLine;
  if (text.startsWith('#') && !hadBreak) return ' ';
  if (!inside && last === '}') return `\n${newLine}`;
  if (inside?.fields) {
    if (last === '{') return text === '}' ? '' : newLine;
    if (text === '}') return newLine;
    const isTypeCondition = last === 'on' && beforePrevious === '...';
    const startsField =
      (text === '...' || WORD.test(text) || text.startsWith('#')) &&
      !isTypeCondition &&
      (WORD.test(last) || [')', '}', ']', '!', ',', '"'].includes(last.at(-1) ?? ''));
    if (startsField) return hadBlank ? `\n${newLine}` : newLine;
  } else if (hadBreak) {
    return newLine;
  }
  return inline(last, text, gap);
}

function inline(last: string, text: string, gap: string): string {
  if ([':', '!', ')', ']', ','].includes(text)) return '';
  if (['(', '[', '$', '@'].includes(last)) return '';
  if (text === '(' && WORD.test(last)) return '';
  if (last === '...' && text !== 'on' && WORD.test(text)) return '';
  if ((last === '{' && text === '}') || (!gap && isGlued(last, text))) return '';
  return ' ';
}

/** `{{n}}0`, hay một ký tự lạ: tách ra là đổi nghĩa. */
const isGlued = (last: string, text: string): boolean =>
  [last, text].some((one) => one.startsWith('{{')) ||
  [last, text].some((one) => !PUNCTUATION.test(one) && !WORD.test(one) && !one.startsWith('"'));

function broken(source: string, at: number): EngineError {
  const lines = source.slice(0, at).split('\n');
  const detail = { line: lines.length, column: [...(lines.at(-1) ?? '')].length + 1 };
  const message = t(
    'line {line}, column {column}: a bracket or string is not closed correctly',
    detail,
  );
  return new EngineError({ code: 'refused', message, detail });
}
