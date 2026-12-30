import type { ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Answer, Card, Heading } from './Parts';
import { type Loaded, useRemote } from './remote';
import type { SectionId } from './Sections';
import styles from './server.module.css';
import { Glance } from './upkeep/Glance';
import { agoOr, spanOf } from './words';

export function Overview({
  server,
  own = 0,
  upkeep,
  go,
}: {
  server: string;
  /** How many of the reader's own keys expire soon. The tab already has a line about those. */
  own?: number;
  /** Holds nothing for someone who is not the owner. */
  upkeep?: Loaded<ServerStatus | null>;
  go: (to: SectionId) => void;
}) {
  const overview = useRemote(`${server}/overview`, () => call('remote.overview', { server }));
  const app = useSession((state) => state.app?.version);
  return (
    <>
      <Heading title={t('Overview')}>
        <Button
          size="sm"
          busy={overview.loading || upkeep?.loading}
          onClick={() => {
            void overview.reload();
            void upkeep?.reload();
          }}
        >
          {t('Refresh')}
        </Button>
      </Heading>
      <Answer from={overview}>
        {(found) =>
          found === null ? (
            <Banner kind="info">
              {t('This server is older than the app and has no overview. Update the server.')}
            </Banner>
          ) : (
            <>
              {(found.invited > 0 || found.keysExpiring > own) && (
                <div className={styles.section}>
                  {found.invited > 0 && (
                    <Banner
                      kind="info"
                      actions={
                        <Button size="sm" onClick={() => go('members')}>
                          {t('Show members')}
                        </Button>
                      }
                    >
                      {t(
                        '{count} invited {count:person has|people have} not chosen a password yet.',
                        { count: found.invited },
                      )}
                    </Banner>
                  )}
                  {found.keysExpiring > own && (
                    <Banner
                      kind="warn"
                      actions={
                        <Button size="sm" onClick={() => go('teamKeys')}>
                          {t('Show keys')}
                        </Button>
                      }
                    >
                      {t('{count} API {count:key expires|keys expire} within 7 days.', {
                        count: found.keysExpiring,
                      })}
                    </Banner>
                  )}
                </div>
              )}
              {app !== undefined && isBehind(found.version, app) && (
                <Banner kind="info">
                  {t(
                    'This server runs {server} and this app is {app}. Update the server to get what is new.',
                    { server: found.version, app },
                  )}
                </Banner>
              )}
              <div className={styles.cards}>
                <Card name={t('Version')} value={found.version} />
                <Card name={t('Running for')} value={spanOf(found.runningFor)} />
                <Card
                  name={t('Members')}
                  value={String(found.people)}
                  note={t('{invited} invited · {off} turned off', {
                    invited: found.invited,
                    off: found.turnedOff,
                  })}
                />
                <Card
                  name={t('Online now')}
                  value={String(found.online.length)}
                  note={found.online.map((one) => one.name).join(', ')}
                />
                {upkeep?.data && <Glance status={upkeep.data} />}
              </div>
              <div className={styles.section}>
                <h3 className={styles.subtitle}>{t('Workspaces')}</h3>
                {found.workspaces.length === 0 ? (
                  <p className={styles.dim}>
                    {t('No workspace has been shared with this server yet.')}
                  </p>
                ) : (
                  <div className={styles.scroll}>
                    <table className={styles.table}>
                      <thead>
                        <tr>
                          <th>{t('Name')}</th>
                          <th className={styles.end}>{t('Items')}</th>
                          <th className={styles.end}>{t('Size')}</th>
                          <th>{t('Last change')}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {found.workspaces.map((workspace) => (
                          <tr key={workspace.id}>
                            <td>{workspace.name}</td>
                            <td className={styles.end}>{workspace.items}</td>
                            <td className={`${styles.end} ${styles.nowrap}`}>
                              {formatBytes(workspace.bytes)}
                            </td>
                            <td className={styles.nowrap}>
                              {agoOr(workspace.changedAt, t('Never§time'))}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            </>
          )
        }
      </Answer>
    </>
  );
}

// The server does not look for releases itself; the app, released with it, is what knows.
function isBehind(server: string, app: string): boolean {
  return server.localeCompare(app, 'en', { numeric: true }) < 0;
}
