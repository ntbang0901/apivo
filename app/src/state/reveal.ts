import { create } from 'zustand';
import type { Doc } from '@/engine/api';
import { valueText } from './localValues';

/** Một đoạn chữ trong một phần tử của cây. */
export interface TextSpot {
  /** JSON pointer của ô, ví dụ `/headers/0/value` hay `/scripts/afterResponse`. */
  pointer: string;
  from: number;
  to: number;
}

export interface Target extends TextSpot {
  id: string;
  /** `false` khi người dùng đang đi tiếp trong danh sách, con trỏ phải ở lại đó. */
  focus: boolean;
  /** Khác nhau ở mỗi lần gọi, để bấm lại cùng một chỗ vẫn có tác dụng. */
  at: number;
}

/** Ô cần tìm có thể chưa kịp hiện, nhưng lâu hơn thế này thì người dùng đã chuyển sang việc khác. */
const PATIENCE = 4_000;

export const useTarget = create<{ target: Target | null }>(() => ({ target: null }));

/** Đưa người dùng tới đúng đoạn chữ. Ô nhập chứa nó tự nhận khi đang hiện hoặc vừa hiện ra. */
export function reveal(target: Omit<Target, 'at'>): void {
  useTarget.setState({ target: { ...target, at: performance.now() } });
}

/** Chữ ở một JSON pointer của tài liệu. */
export function textAt(doc: Doc, pointer: string): string {
  let value: unknown = doc;
  for (const part of pointer.split('/').slice(1)) {
    const key = part.replaceAll('~1', '/').replaceAll('~0', '~');
    value = (value as Record<string, unknown> | undefined)?.[key];
  }
  return valueText((value ?? null) as Parameters<typeof valueText>[0]);
}

/**
 * Như `reveal`, cho vị trí đếm trên chữ của `doc`. Ô nhập tính dấu xuống dòng kiểu Windows là một
 * ký tự, trong file thì là hai.
 */
export function revealIn(doc: Doc, target: Omit<Target, 'at'>): void {
  const text = textAt(doc, target.pointer);
  const shown = (at: number) => at - (text.slice(0, at).match(/\r\n/g)?.length ?? 0);
  reveal({ ...target, from: shown(target.from), to: shown(target.to) });
}

export const isFresh = ({ at }: Target): boolean => performance.now() - at < PATIENCE;

export function reached(target: Target): void {
  if (useTarget.getState().target === target) useTarget.setState({ target: null });
}
