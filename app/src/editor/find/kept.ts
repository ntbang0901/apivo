import { create } from 'zustand';
import type { Role } from './matches';

export interface Kept {
  search: string;
  replace: string;
  caseSensitive: boolean;
  wholeWord: boolean;
  regexp: boolean;
  keepCase: boolean;
  role: Role;
  /** Đang mở hàng thay. */
  open: boolean;
  /** Vừa mở bằng phím của ô thay, nên con trỏ vào ô thay chứ không vào ô tìm. */
  toReplace: boolean;
  width: number;
  /** Những chữ đã tìm, mới nhất ở đầu. */
  past: string[];
}

export const WIDTH = 400;

/** Sang khung khác rồi tìm tiếp thì vẫn chữ đó, kiểu đó, cỡ ô đó. */
export const useKept = create<Kept>(() => ({
  search: '',
  replace: '',
  caseSensitive: false,
  wholeWord: false,
  regexp: false,
  keepCase: false,
  role: 'all',
  open: false,
  toReplace: false,
  width: WIDTH,
  past: [],
}));

export function remember(): void {
  const { search, past } = useKept.getState();
  if (!search) return;
  useKept.setState({ past: [search, ...past.filter((one) => one !== search)].slice(0, 30) });
}
