import { type RefObject, useEffect } from 'react';
import { create } from 'zustand';

interface Aim {
  list: string;
  /** Chỗ con trỏ đang đứng lúc hẹn. */
  from: Element | null;
}

const useAim = create<{ aim: Aim | null }>(() => ({ aim: null }));

/** Hẹn đưa con trỏ bàn phím vào danh sách này, ngay hoặc khi nó hiện ra. */
export const aimAt = (list: string): void =>
  useAim.setState({ aim: { list, from: document.activeElement } });

export const setupList = (tab: string): string => `setup ${tab}`;
export const resultList = (run: number): string => `result ${run}`;
export const HISTORY = 'history';

/** Danh sách có tên `list` nhận con trỏ khi được hẹn. */
export function useAimed(list: string | undefined, box: RefObject<HTMLElement | null>): void {
  const aim = useAim((state) => state.aim);
  useEffect(() => {
    if (!aim || aim.list !== list) return;
    useAim.setState({ aim: null });
    const now = document.activeElement;
    // Người dùng đã tự sang chỗ khác trong lúc chờ thì không giật con trỏ về.
    if (now === aim.from || now === document.body) box.current?.focus({ preventScroll: true });
  }, [aim, list, box]);
}
