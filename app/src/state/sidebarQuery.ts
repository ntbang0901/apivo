import { create } from 'zustand';

/**
 * Chữ trong ô lọc chung của thanh bên. Ô đó do cây vẽ, còn mục nào đang mở cũng lọc theo nó, nên chữ
 * nằm ở đây.
 */
export const useSidebarQuery = create<{ query: string }>(() => ({ query: '' }));
