import { remember, useMemory } from './memory';
import { openTab } from './tabs';

const KEY = 'settings page';

export const useSettingsPage = () => useMemory<string>(KEY, 'general', 'app');

/** Mở tab cài đặt. Có `page` thì tới thẳng trang đó, ví dụ từ lời nhắc về proxy. */
export function openSettings(page?: string): void {
  if (page) remember(KEY, page, 'app');
  openTab({ type: 'settings', id: 'app' });
}
