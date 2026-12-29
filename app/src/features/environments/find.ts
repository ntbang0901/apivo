import { create } from 'zustand';

/** The text being searched in the Variables panel, remembered per tab. */
export const useFind = create<{ queries: Record<string, string> }>(() => ({ queries: {} }));

export const findVariables = (tab: string, query: string): void =>
  useFind.setState(({ queries }) => ({ queries: { ...queries, [tab]: query } }));
