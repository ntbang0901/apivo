import type { VisibleVariable } from '@/engine/api';
import { TRIAL } from '@/state/trials';
import { findVariable } from '@/state/variables';
import { isBuiltIn, readExpression } from './expression';

/** A stretch of text in an input: plain text, or a `{{variable}}`. */
export interface Piece {
  text: string;
  from: number;
  /** The variable name, when this stretch is `{{name}}`. */
  name?: string;
}

const PLACE = /\{\{([^{}]*)\}\}/g;

export function splitTemplate(text: string): Piece[] {
  const pieces: Piece[] = [];
  let from = 0;
  for (const match of text.matchAll(PLACE)) {
    if (match.index > from) pieces.push({ text: text.slice(from, match.index), from });
    pieces.push({ text: match[0], from: match.index, name: match[1] ?? '' });
    from = match.index + match[0].length;
  }
  if (from < text.length) pieces.push({ text: text.slice(from), from });
  return pieces;
}

/** `empty` is declared without a value, `trial` is using a typed trial value. */
export type VariableState = 'known' | 'secret' | 'dynamic' | 'trial' | 'empty' | 'unknown';

export function variableState(name: string, variables: VisibleVariable[]): VariableState {
  const variable = findVariable(variables, name);
  if (variable) return stateOf(variable);
  const expression = readExpression(name);
  if (!expression) return isBuiltIn(name) ? 'dynamic' : 'unknown';
  if (expression.strange) return 'unknown';
  const states = expression.variables.map((one) => variableState(one, variables));
  const worst = (['unknown', 'empty', 'trial'] as const).find((state) => states.includes(state));
  return worst ?? (expression.source.kind === 'variable' ? (states[0] ?? 'known') : 'dynamic');
}

function stateOf({ scope, secret, empty }: VisibleVariable): VariableState {
  if (scope === TRIAL) return 'trial';
  if (empty) return 'empty';
  return secret ? 'secret' : 'known';
}

/** The variable name the card will edit: the missing one first. `null` when there is no variable. */
export function nameToEdit(name: string, variables: VisibleVariable[]): string | null {
  if (findVariable(variables, name)) return name;
  const expression = readExpression(name);
  if (!expression) return isBuiltIn(name) ? null : name;
  const own = expression.variables.filter((one) => !isBuiltIn(one));
  return own.find((one) => variableState(one, variables) === 'unknown') ?? own[0] ?? null;
}

/** The `{{…}}` stretch containing this position. */
export function pieceAt(text: string, at: number): Piece | null {
  const inside = ({ text: part, from, name }: Piece) =>
    name !== undefined && at >= from && at <= from + part.length;
  return splitTemplate(text).find(inside) ?? null;
}

/** The part of a variable name half typed before the cursor, after `{{`. */
export function typingName(text: string, caret: number): { from: number; name: string } | null {
  const start = text.lastIndexOf('{{', caret - 1);
  if (start < 0 || start + 2 > caret) return null;
  const name = text.slice(start + 2, caret);
  return /[{}\n]/.test(name) ? null : { from: start, name };
}

/**
 * Where the replaced range ends when a suggestion is chosen: includes the rest of the name and `}}` if
 * present. Inside an expression it stops before the next `|` (`isPiped`), so later functions stay.
 */
export function endOfPlace(text: string, caret: number): { to: number; isPiped: boolean } {
  // A quote means we have left the name: in `{"a":{"b":"{{ho"}}` the last two braces belong to the JSON.
  const [whole = '', name = '', pipe] =
    /^([^{}|"'\n]*)(?:\}\}|(\|)[^{}\n]*\}\})/.exec(text.slice(caret)) ?? [];
  if (pipe) return { to: caret + name.trimEnd().length, isPiped: true };
  return { to: caret + whole.length, isPiped: false };
}

/** The value shown in suggestions and on the variable card. */
export function shownValue({ value, secret }: VisibleVariable): string {
  if (secret) return '••••••';
  return typeof value === 'string' ? value : JSON.stringify(value ?? '');
}
