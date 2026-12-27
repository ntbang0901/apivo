import { create } from 'zustand';

/** Chữ đang tìm trong khung Biến, nhớ riêng theo từng tab. */
export const useFind = create<{ queries: Record<string, string> }>(() => ({ queries: {} }));

export const findVariables = (tab: string, query: string): void =>
  useFind.setState(({ queries }) => ({ queries: { ...queries, [tab]: query } }));
