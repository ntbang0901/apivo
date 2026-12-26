import { create } from 'zustand';
import { openTab } from './tabs';

/** Tên mục cần tìm khi trang két vừa được mở từ nơi khác. */
export const useVaultSearch = create<{ query: string }>(() => ({ query: '' }));

export function openVault(name?: string): void {
  if (name !== undefined) useVaultSearch.setState({ query: name });
  openTab({ type: 'vault', id: 'vault' });
}
