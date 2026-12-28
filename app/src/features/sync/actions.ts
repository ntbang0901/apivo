import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { refresh, useSync } from './state';

export const openSyncView = () => showArea('sidebar', 'sync');

export async function syncNow(): Promise<void> {
  const state = await attempt(t("Couldn't sync"), () => call('sync.now'));
  if (state) useSync.setState({ state });
}

export async function setPaused(paused: boolean): Promise<void> {
  const state = await attempt(t("Couldn't make the change"), () =>
    call(paused ? 'sync.pause' : 'sync.resume'),
  );
  if (state) useSync.setState({ state });
}

export async function disconnect(): Promise<void> {
  const agreed = await confirm({
    title: t('Disconnect this workspace from the server?'),
    message: t(
      'Files on this machine and on the server are kept. If you connect again later, both sides are compared from scratch.',
    ),
    confirmLabel: t('Disconnect'),
    danger: true,
  });
  if (!agreed) return;
  const done = await attempt(t("Couldn't disconnect"), async () => {
    await call('sync.disconnect');
    return true;
  });
  await refresh();
  if (done) toast(t('Disconnected'), { kind: 'ok' });
}
