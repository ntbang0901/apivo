import { create } from 'zustand';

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

export const isFresh = ({ at }: Target): boolean => performance.now() - at < PATIENCE;

export function reached(target: Target): void {
  if (useTarget.getState().target === target) useTarget.setState({ target: null });
}
