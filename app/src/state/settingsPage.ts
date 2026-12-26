import { remember, useMemory } from './memory';
import { reveal } from './reveal';
import { openTab } from './tabs';

const KEY = 'settings page';

/** Tên của tab cài đặt trong `reveal`, nơi `pointer` là tên của dòng cài đặt. */
export const SETTINGS = 'settings';

export const useSettingsPage = () => useMemory<string>(KEY, 'general', 'app');

/**
 * Mở tab cài đặt. Có `page` thì tới thẳng trang đó, ví dụ từ lời nhắc về proxy. Có `row` thì cuộn
 * tới dòng mang tên đó và làm nó sáng lên.
 */
export function openSettings(page?: string, row?: string): void {
  if (page) remember(KEY, page, 'app');
  openTab({ type: 'settings', id: 'app' });
  if (row) reveal({ id: SETTINGS, pointer: row, from: 0, to: 0, focus: true });
}
