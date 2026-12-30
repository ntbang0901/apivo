import type { ServerSettings, ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Answer, Heading } from '../Parts';
import { type Loaded, useRemote } from '../remote';
import { Backups } from './Backups';
import { Copies } from './Copies';
import { Health } from './Health';
import { Keep } from './Keep';

/** How the server is doing, its backups and what it keeps. For its owner. */
export function Operations({
  server,
  upkeep,
}: {
  server: string;
  upkeep: Loaded<ServerStatus | null>;
}) {
  if (upkeep.data) return <Current server={server} upkeep={upkeep} status={upkeep.data} />;
  return (
    <>
      <Heading title={t('Operations')}>
        <Button size="sm" busy={upkeep.loading} onClick={() => void upkeep.reload()}>
          {t('Refresh')}
        </Button>
      </Heading>
      <Answer from={upkeep}>
        {() => (
          <Banner kind="info">
            {t('This server is older than the app. Update the server to look after it here.')}
          </Banner>
        )}
      </Answer>
    </>
  );
}

function Current({
  server,
  upkeep,
  status,
}: {
  server: string;
  upkeep: Loaded<ServerStatus | null>;
  status: ServerStatus;
}) {
  const copies = useRemote(`${server}/copies`, () => call('remote.backupCopies', { server }));
  const settings = useRemote<ServerSettings>(`${server}/upkeepSettings`, () =>
    call('remote.upkeepSettings', { server }),
  );
  const all = [upkeep, copies, settings];
  return (
    <>
      <Heading title={t('Operations')}>
        <Button
          size="sm"
          busy={all.some((one) => one.loading)}
          onClick={() => {
            for (const one of all) void one.reload();
          }}
        >
          {t('Refresh')}
        </Button>
      </Heading>
      <Answer from={upkeep}>
        {() => (
          <>
            <Health status={status} />
            <Backups server={server} status={status} reload={upkeep.reload} />
            <Copies server={server} copies={copies} copied={upkeep.reload} />
            <Keep server={server} settings={settings} />
          </>
        )}
      </Answer>
    </>
  );
}
