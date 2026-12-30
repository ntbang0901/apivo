import { useState } from 'react';
import type { ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { act } from '../confirm';
import { OFF_SITE } from './checks';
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
  const [busy, setBusy] = useState<'download' | 'enough' | null>(null);
  const [warned, setWarned] = useState(false);
  const left = status?.checks.find((check) => check.id === OFF_SITE);
  const stays = left?.ok === false;
  if (stays && !warned) setWarned(true);
  const remind = (wanted: boolean) =>
    act(
      server,
      wanted ? t("Couldn't change the reminder") : t("Couldn't turn the reminder off"),
      () => call('remote.setUpkeepSettings', { server, remind: wanted }),
    );
  const enough = async () => {
    setBusy('enough');
    const done = await remind(false);
    await changed();
    setBusy(null);
    if (!done) return;
    toast(t('Reminder turned off'), {
      kind: 'ok',
      description: t('You can turn it on again under Operations.'),
      action: { label: t('Undo'), run: () => void remind(true).then(changed) },
    });
  };
  const take = async () => {
    const working = (on: boolean) => setBusy(on ? 'download' : null);
    if (await download(server, { working })) await changed();
  };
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
              <Button
                size="sm"
                busy={busy === 'download'}
                disabled={busy === 'enough'}
                onClick={() => void take()}
              >
                {t('Download one now…')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                busy={busy === 'enough'}
                disabled={busy === 'download'}
                onClick={() => void enough()}
              >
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
      {/* Often answered by a click further down, so its line stays until it is closed. */}
      {warned && left?.ok && status?.backups.remind && (
        <Banner
          kind="ok"
          actions={
            <Button size="sm" variant="ghost" onClick={() => setWarned(false)}>
              {t('Close')}
            </Button>
          }
        >
          {t('A backup has left this server. The reminder returns after a week without one.')}
        </Banner>
      )}
    </>
  );
}
