import { create } from 'zustand';

/** Phần đang xem của trang két. */
export const useVaultView = create<{ view: 'items' | 'grants' }>(() => ({ view: 'items' }));
