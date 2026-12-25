import type { VisibleVariable } from '@/engine/api';
import { findVariable } from '@/state/variables';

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

export type VariableState = 'known' | 'secret' | 'dynamic' | 'unknown';

export function variableState(name: string, variables: VisibleVariable[]): VariableState {
  if (name.startsWith('$')) return 'dynamic';
  const variable = findVariable(variables, name);
  if (!variable) return 'unknown';
  return variable.secret ? 'secret' : 'known';
}

/** Phần tên biến đang gõ dở ngay trước con trỏ, sau dấu `{{`. */
export function typingName(text: string, caret: number): { from: number; name: string } | null {
  const start = text.lastIndexOf('{{', caret - 1);
  if (start < 0 || start + 2 > caret) return null;
  const name = text.slice(start + 2, caret);
  return /[{}\n]/.test(name) ? null : { from: start, name };
}

/** Nơi kết thúc chỗ cần thay khi chọn một gợi ý: gồm phần còn lại của tên và `}}` nếu đã có. */
export function endOfPlace(text: string, caret: number): number {
  const rest = /^[^{}\s]*\}\}/.exec(text.slice(caret));
  return caret + (rest?.[0].length ?? 0);
}

/** Giá trị để hiện trong gợi ý và trong thẻ của biến. */
export function shownValue({ value, secret }: VisibleVariable): string {
  if (secret) return '••••••';
  return typeof value === 'string' ? value : JSON.stringify(value ?? '');
}
