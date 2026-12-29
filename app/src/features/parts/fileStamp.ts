import { create } from 'zustand';

/**
 * Increments when the app just wrote a file without knowing which item it belongs to, so no event reports it.
 */
export const useFileStamp = create<{ at: number }>(() => ({ at: 0 }));

export const fileWritten = (): void => useFileStamp.setState(({ at }) => ({ at: at + 1 }));
