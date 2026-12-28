import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { refresh, useSync } from './state';

export const openSyncView = () => showArea('sidebar', 'sync');

export async function syncNow(): Promise<void> {
  const state = await attempt(t('Chưa đồng bộ được'), () => call('sync.now'));
  if (state) useSync.setState({ state });
}

export async function setPaused(paused: boolean): Promise<void> {
  const state = await attempt(t('Chưa đổi được'), () =>
    call(paused ? 'sync.pause' : 'sync.resume'),
  );
  if (state) useSync.setState({ state });
}

export async function disconnect(): Promise<void> {
  const agreed = await confirm({
    title: t('Bỏ nối workspace này với server?'),
    message: t(
      'File ở máy này giữ nguyên, bản trên server cũng giữ nguyên. Nối lại sau thì hai bên được so lại từ đầu.',
    ),
    confirmLabel: t('Bỏ nối'),
    danger: true,
  });
  if (!agreed) return;
  const done = await attempt(t('Chưa bỏ nối được'), async () => {
    await call('sync.disconnect');
    return true;
  });
  await refresh();
  if (done) toast(t('Đã bỏ nối'), { kind: 'ok' });
}
