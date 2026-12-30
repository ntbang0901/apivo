import { COMMAND } from '@/brand/name';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';
import { act } from '../confirm';

interface Options {
  /** A particular backup; without it the newest, which the server makes first when it has none. */
  name?: string;
  /** Told when the download begins, which is after the question where to, and when it ends. */
  working: (busy: boolean) => void;
}

/** Asks where, then writes a backup of the server there. `false` when nothing was written. */
export async function download(server: string, { name, working }: Options): Promise<boolean> {
  const path = await platform.pickSavePath({
    title: t('Save the backup'),
    name: name ?? `${COMMAND}-server.${COMMAND}backup`,
  });
  if (!path) return false;
  working(true);
  const done = await act(server, t("Couldn't download the backup"), () =>
    call('remote.downloadBackup', { server, path, ...(name && { name }) }),
  );
  working(false);
  if (!done) return false;
  const saved = done.value.path;
  toast(t('Backup saved'), {
    kind: 'ok',
    description: saved,
    action: { label: t('Show file'), run: () => void platform.reveal(saved) },
  });
  return true;
}
