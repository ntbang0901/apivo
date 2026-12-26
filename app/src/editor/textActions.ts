import type { LucideIcon } from 'lucide-react';

/** Một việc làm được với đoạn chữ đang bôi chọn trong ô nhận `{{biến}}`. */
export interface TextAction {
  id: string;
  order: number;
  title: () => string;
  icon: LucideIcon;
  /** Trả về chữ để thay vào chỗ đó, hoặc `null` khi người dùng đổi ý. */
  run: (text: string) => Promise<string | null>;
}

/** Đoạn chữ đang bôi chọn, và cách thay nó. */
export interface Selected {
  text: string;
  replace: (text: string) => void;
}

let actions: TextAction[] = [];

export function addTextActions(more: TextAction[]): void {
  actions = [...actions, ...more].toSorted((a, b) => a.order - b.order);
}

export const textActions = (): TextAction[] => actions;

/** Ngắn hơn thì chưa thành bí mật hay giá trị nào đáng đặt tên. */
const SHORTEST = 4;
/** Đợi người dùng chọn xong hẳn, để thanh nút không nháy theo con trỏ. */
export const SETTLE = 400;

/** Đoạn đã có biến bên trong thì không cất nguyên vào một chỗ được. */
export const isWorthy = (text: string): boolean =>
  text.trim().length >= SHORTEST && !/\{\{|\}\}/.test(text);

let last: Selected | null = null;

/** Nhớ lại để lệnh trong bảng lệnh vẫn dùng được, dù lúc đó con trỏ đã rời ô. */
export function keepSelected(selected: Selected | null): void {
  last = selected;
}

export const lastSelected = (): Selected | null => last;

export async function runTextAction(
  action: TextAction,
  { text, replace }: Selected,
): Promise<void> {
  const next = await action.run(text);
  if (next !== null) replace(next);
}
