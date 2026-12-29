import type { DynamicVariable, VariableFunction } from '@/engine/api';
import { known } from './dynamic';

/** Where a `{{…}}` takes its value from, before passing through the functions. */
export type Source =
  | { kind: 'variable'; name: string }
  | { kind: 'question'; name: string; masked: boolean }
  | { kind: 'file'; path: string }
  | { kind: 'response'; request: string; path: string };

export interface Expression {
  source: Source;
  /** The functions in running order, written as the user wrote them. */
  calls: string[];
  /** Names of the variables read, including those inside function arguments. */
  variables: string[];
  /** A function name that does not exist. */
  strange: string | null;
}

/**
 * Reads what is between the two pairs of braces exactly as the engine does, for highlighting and suggestions.
 * `null` when it is just a variable name. The engine still computes the value and reports errors.
 */
export function readExpression(
  text: string,
  functions: readonly VariableFunction[] = known.functions,
): Expression | null {
  const start = text.trimStart();
  if (start.startsWith('?')) return question(start.slice(1), functions);
  const [first = '', ...rest] = split(text, '|');
  const source = special(first.trim());
  if (!source && (!rest.length || !first.trim())) return null;
  if (!rest.every((part) => /^[a-zA-Z0-9]+\s*(\(.*\))?$/s.test(part.trim()))) return null;
  return finish(source ?? { kind: 'variable', name: first.trim() }, rest, functions);
}

function finish(
  source: Source,
  parts: string[],
  functions: readonly VariableFunction[],
): Expression {
  const calls = parts.map((part) => part.trim());
  const variables = source.kind === 'variable' ? [source.name] : [];
  for (const call of calls) {
    const inside = /\((.*)\)$/s.exec(call)?.[1] ?? '';
    for (const argument of split(inside, ',').map((one) => one.trim())) {
      if (argument && !/^['"]/.test(argument)) variables.push(argument);
    }
  }
  const strange = functions.length
    ? calls.map(nameOfCall).find((name) => !functions.some((one) => one.name === name))
    : undefined;
  return { source, calls, variables, strange: strange ?? null };
}

const nameOfCall = (call: string): string => call.split('(')[0]?.trim() ?? '';

/**
 * Choices and functions share the `|` sign. Only the trailing parts that name a real function, after a space,
 * are functions.
 */
function question(text: string, functions: readonly VariableFunction[]): Expression | null {
  const parts = split(text, '|');
  const calls: string[] = [];
  while (parts.length > 1) {
    const last = parts.at(-1) ?? '';
    const isCall = functions.some(({ name }) => name === nameOfCall(last.trim()));
    if (!isCall || !parts.at(-2)?.endsWith(' ')) break;
    calls.unshift(last);
    parts.pop();
  }
  const [head = ''] = parts;
  const masked = head.trimStart().startsWith('*');
  const name = head
    .replace(masked ? /^\s*\*/ : '', '')
    .split('=')[0]
    ?.trim();
  return name ? finish({ kind: 'question', name, masked }, calls, functions) : null;
}

function special(text: string): Source | null {
  const [, kind, inside = ''] = /^\$(file|response)\s*\((.*)\)$/s.exec(text) ?? [];
  if (!kind) return null;
  const [first = '', second = ''] = split(inside, ',').map(unquote);
  return kind === 'file'
    ? { kind, path: first }
    : { kind: 'response', request: first, path: second };
}

function unquote(text: string): string {
  const [, , inside] = /^(['"])(.*)\1$/s.exec(text.trim()) ?? [];
  return (inside ?? '').replace(/\\(['"\\])/g, '$1');
}

/** Cuts at `separator` outside quotes and parentheses. Quotes only mean something inside parentheses. */
function split(text: string, separator: '|' | ','): string[] {
  const parts: string[] = [];
  let start = 0;
  let depth = 0;
  let quote = '';
  for (let at = 0; at < text.length; at++) {
    const letter = text[at] ?? '';
    if (quote) {
      if (letter === '\\') at++;
      else if (letter === quote) quote = '';
    } else if (/['"]/.test(letter) && (depth || separator === ',')) quote = letter;
    else if (letter === '(') depth++;
    else if (letter === ')') depth = Math.max(0, depth - 1);
    else if (letter === separator && !depth) {
      parts.push(text.slice(start, at));
      start = at + 1;
    }
  }
  return [...parts, text.slice(start)];
}

/** Position of the last `|` separating functions. `-1` when there is none. */
export function lastPipe(text: string): number {
  const parts = split(text, '|');
  return parts.length < 2 ? -1 : text.length - (parts.at(-1)?.length ?? 0) - 1;
}

/** Writes text as a quoted argument of a function. */
export function quoteArgument(text: string): string {
  const quote = text.includes("'") && !text.includes('"') ? '"' : "'";
  return quote + text.replaceAll('\\', '\\\\').replaceAll(quote, `\\${quote}`) + quote;
}

/** The request name as the user set it, without the ID the picker adds so renaming does not break it. */
export const plainName = (request: string): string => request.replace(/ #[\w-]{6,}$/, '');

/** Variables nobody has to declare. */
export const isBuiltIn = (name: string): boolean => /^(\$|env:)/.test(name);

export type { DynamicVariable, VariableFunction };
