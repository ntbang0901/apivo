import { useState } from 'react';
import type { ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { act } from '../confirm';
import { download } from './download';

/** What the owner has to hear wherever they are in the tab. */
export function Reminder({
  server,
  status,
  lowDisk,
  changed,
}: {
  server: string;
  status: ServerStatus | null | undefined;
  lowDisk: boolean;
  changed: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const stays = status?.checks.some((check) => check.id === 'off-site' && !check.ok) ?? false;
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    await work();
    await changed();
    setBusy(false);
  };
  const enough = () =>
    act(server, t("Couldn't turn the reminder off"), () =>
      call('remote.setUpkeepSettings', { server, remind: false }),
    );
  return (
    <>
      {lowDisk && (
        <Banner kind="warn">
          {t(
            "The server's disk is almost full. Soon it takes no more files and stops backing up. Free some space on it.",
          )}
        </Banner>
      )}
      {stays && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button size="sm" busy={busy} onClick={() => void run(() => download(server))}>
                {t('Download one now…')}
              </Button>
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(enough)}>
                {t('I have another way')}
              </Button>
            </>
          }
        >
          {t(
            'No backup has left this server in the last seven days. If its disk dies, the backups go with it.',
          )}
        </Banner>
      )}
    </>
  );
}
