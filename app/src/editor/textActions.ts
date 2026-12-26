import type { LucideIcon } from 'lucide-react';
import type { FocusedText } from './focused';

/** Một việc làm được với chữ đang bôi chọn trong ô nhập, như cất nó vào biến hay vào két. */
export interface TextAction {
  id: string;
  order: number;
  title: () => string;
  icon: LucideIcon;
  run: (field: FocusedText) => unknown;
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

/**
 * Thay đoạn `value` vừa cất bằng chỗ lấy `name`. `false` khi script không nhận được ở chỗ đó,
 * `undefined` khi ô chỉ để đọc hoặc đã sang nội dung khác trong lúc hộp thoại mở.
 */
export const putBack = (field: FocusedText, value: string, name: string): boolean | undefined =>
  field.element.isConnected && field.selected() === value ? field.use?.(name) : undefined;
