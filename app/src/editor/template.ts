import type { VisibleVariable } from '@/engine/api';
import { TRIAL } from '@/state/trials';
import { findVariable } from '@/state/variables';
import { isBuiltIn, readExpression } from './expression';

/** Một đoạn chữ trong ô nhập: chữ thường, hoặc một chỗ `{{biến}}`. */
export interface Piece {
  text: string;
  from: number;
  /** Tên biến, khi đoạn này là `{{tên}}`. */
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

/** `empty` là đã khai báo mà chưa có giá trị, `trial` là đang dùng giá trị gõ thử. */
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

/** Tên biến mà thẻ sẽ cho sửa: chỗ còn thiếu đứng trước. `null` khi không có biến nào. */
export function nameToEdit(name: string, variables: VisibleVariable[]): string | null {
  if (findVariable(variables, name)) return name;
  const expression = readExpression(name);
  if (!expression) return isBuiltIn(name) ? null : name;
  const own = expression.variables.filter((one) => !isBuiltIn(one));
  return own.find((one) => variableState(one, variables) === 'unknown') ?? own[0] ?? null;
}

/** Đoạn `{{…}}` chứa vị trí này. */
export function pieceAt(text: string, at: number): Piece | null {
  const inside = ({ text: part, from, name }: Piece) =>
    name !== undefined && at >= from && at <= from + part.length;
  return splitTemplate(text).find(inside) ?? null;
}

/** Phần tên biến đang gõ dở ngay trước con trỏ, sau dấu `{{`. */
export function typingName(text: string, caret: number): { from: number; name: string } | null {
  const start = text.lastIndexOf('{{', caret - 1);
  if (start < 0 || start + 2 > caret) return null;
  const name = text.slice(start + 2, caret);
  return /[{}\n]/.test(name) ? null : { from: start, name };
}

/**
 * Nơi kết thúc chỗ cần thay khi chọn một gợi ý: gồm phần còn lại của tên và `}}` nếu đã có. Đứng trong
 * một biểu thức thì dừng trước dấu `|` kế tiếp (`isPiped`), để các hàm phía sau còn nguyên.
 */
export function endOfPlace(text: string, caret: number): { to: number; isPiped: boolean } {
  // Dấu nháy là đã ra khỏi tên: trong `{"a":{"b":"{{ho"}}` thì hai dấu ngoặc cuối là của JSON.
  const [whole = '', name = '', pipe] =
    /^([^{}|"'\n]*)(?:\}\}|(\|)[^{}\n]*\}\})/.exec(text.slice(caret)) ?? [];
  if (pipe) return { to: caret + name.trimEnd().length, isPiped: true };
  return { to: caret + whole.length, isPiped: false };
}

/** Giá trị để hiện trong gợi ý và trong thẻ của biến. */
export function shownValue({ value, secret }: VisibleVariable): string {
  if (secret) return '••••••';
  return typeof value === 'string' ? value : JSON.stringify(value ?? '');
}
