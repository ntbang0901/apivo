import { COMMAND } from '@/brand/name';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';
import { act } from '../confirm';

/**
 * Asks where, then writes a backup of the server there: the one named, or the newest, which the
 * server makes first when it has none. `false` when nothing was written.
 */
export async function download(server: string, name?: string): Promise<boolean> {
  const path = await platform.pickSavePath({
    title: t('Save the backup'),
    name: name ?? `${COMMAND}-server.${COMMAND}backup`,
  });
  if (!path) return false;
  const done = await act(server, t("Couldn't download the backup"), () =>
    call('remote.downloadBackup', { server, path, ...(name && { name }) }),
  );
  if (done) toast(t('Saved the backup to {path}', { path: done.value.path }), { kind: 'ok' });
  return done !== null;
}
