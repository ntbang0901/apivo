import { type RefObject, useEffect } from 'react';
import { create } from 'zustand';

interface Aim {
  list: string;
  /** Where the cursor was when promised. */
  from: Element | null;
}

const useAim = create<{ aim: Aim | null }>(() => ({ aim: null }));

/** Promises keyboard focus to this list, now or when it appears. */
export const aimAt = (list: string): void =>
  useAim.setState({ aim: { list, from: document.activeElement } });

export const setupList = (tab: string): string => `setup ${tab}`;
export const resultList = (run: number): string => `result ${run}`;
export const HISTORY = 'history';

/** The list named `list` takes focus when promised. */
export function useAimed(list: string | undefined, box: RefObject<HTMLElement | null>): void {
  const aim = useAim((state) => state.aim);
  useEffect(() => {
    if (!aim || aim.list !== list) return;
    useAim.setState({ aim: null });
    const now = document.activeElement;
    // If the user moved elsewhere meanwhile, do not yank focus back.
    if (now === aim.from || now === document.body) box.current?.focus({ preventScroll: true });
  }, [aim, list, box]);
}
