import { create } from 'zustand';

/** Phần đang xem của trang két. */
export const useVaultView = create<{
  view: 'items' | 'stores' | 'grants';
  /** Chỉ hiện những mục lấy từ kho này. */
  store: string | null;
}>(() => ({ view: 'items', store: null }));
