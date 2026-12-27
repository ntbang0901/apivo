import { call } from '@/engine/client';
import { openPlace } from '@/shell/openPlace';
import { docOf } from '@/state/docs';
import { openSettings } from '@/state/settingsPage';
import { nodeOf } from '@/state/tree';

/** Mở chỗ đặt proxy mà mục này đang đi qua: của collection, folder chứa nó, không có thì của app. */
export async function openProxy(id: string): Promise<void> {
  const parent = nodeOf(id)?.parent ?? docOf(id)?.parent;
  const levels = parent ? await call('item.lineage', { id: parent }) : [];
  const own = levels.find((level) => level.settings.proxy);
  if (own?.settings.proxy?.mode !== 'custom') return openSettings('proxy');
  await openPlace(own.id, { pointer: '/settings/proxy/url', from: 0, to: 0 });
}
