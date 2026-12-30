import type { ServerStatus } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Answer, Heading } from '../Parts';
import type { Loaded } from '../remote';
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
  return (
    <>
      <Heading title={t('Operations')}>
        <Button size="sm" busy={upkeep.loading} onClick={() => void upkeep.reload()}>
          {t('Refresh')}
        </Button>
      </Heading>
      <Answer from={upkeep}>
        {(status) =>
          status === null ? (
            <Banner kind="info">
              {t('This server is older than the app. Update the server to look after it here.')}
            </Banner>
          ) : (
            <>
              <Health status={status} />
              <Backups server={server} status={status} reload={upkeep.reload} />
              <Copies server={server} copied={upkeep.reload} />
              <Keep server={server} remind={status.backups.remind} changed={upkeep.reload} />
            </>
          )
        }
      </Answer>
    </>
  );
}
