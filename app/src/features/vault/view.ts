import { create } from 'zustand';

/** The part of the vault page being viewed. */
export const useVaultView = create<{
  view: 'items' | 'stores' | 'grants';
  /** Shows only items taken from this store. */
  store: string | null;
}>(() => ({ view: 'items', store: null }));
