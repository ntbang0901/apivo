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
  /** The replace row is open. */
  open: boolean;
  /** Just opened with the replace key, so focus goes to the replace field rather than search. */
  toReplace: boolean;
  width: number;
  /** Earlier searches, newest first. */
  past: string[];
}

export const WIDTH = 400;

/** Moving to another pane and searching again keeps the same text, options and box size. */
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
