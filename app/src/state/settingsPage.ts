import { remember, useMemory } from './memory';
import { reveal } from './reveal';
import { openTab } from './tabs';

const KEY = 'settings page';

/** The settings tab's name in `reveal`, where `pointer` is a setting row's name. */
export const SETTINGS = 'settings';

export const useSettingsPage = () => useMemory<string>(KEY, 'general', 'app');

/**
 * Opens the settings tab. With `page` it goes to that page, for example from a proxy notice. With `row` it
 * scrolls to that row and highlights it.
 */
export function openSettings(page?: string, row?: string): void {
  if (page) remember(KEY, page, 'app');
  openTab({ type: 'settings', id: 'app' });
  if (row) reveal({ id: SETTINGS, pointer: row, from: 0, to: 0, focus: true });
}
