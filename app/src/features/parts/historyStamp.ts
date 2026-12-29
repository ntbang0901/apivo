import { create } from 'zustand';

/** Increments when something makes the old change history stale without a file change, such as a commit. */
export const useHistoryStamp = create<{ at: number }>(() => ({ at: 0 }));

export const historyMoved = (): void => useHistoryStamp.setState(({ at }) => ({ at: at + 1 }));
