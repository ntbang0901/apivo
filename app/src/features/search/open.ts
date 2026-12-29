import { useSettings } from '@/state/settings';
import { openItem } from '@/state/tabs';
import { openHit } from '../parts/openHit';
import type { Row } from './rows';

/** `focus` is `false` while the user walks the list by keyboard. */
export async function openRow(row: Row, focus: boolean): Promise<void> {
  const { item } = row;
  if (row.type === 'hit') await openHit(item, row.hit, focus);
  else openItem(item.id, { preview: useSettings.getState().previewTabs });
}
