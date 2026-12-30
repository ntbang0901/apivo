import { Plus } from 'lucide-react';
import { useState } from 'react';
import type { KeyInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { Policy } from './KeyParts';
import { KeyTable } from './KeyTable';
import { revokeChosen, revokeEverything } from './keyActions';
import { expiresSoon, isUnused, stateOf } from './keyWords';
import { newKey } from './NewKey';
import { Answer, Heading } from './Parts';
import { useRemote, useServers } from './remote';
import styles from './server.module.css';

type Filter = 'all' | 'unused' | 'forever' | 'soon';

export function Keys({ server, team }: { server: string; team: boolean }) {
  const keys = useRemote(`${server}/${team}`, () => call('remote.keys', { server, team }));
  const workspaces = useRemote(server, () => call('remote.workspaces', { server }));
  const me = useServers()?.find((one) => one.id === server)?.account?.id;
  const now = useToday();
  const [filter, setFilter] = useState<Filter>('all');
  const [chosen, choose] = useState<ReadonlySet<string>>(new Set());
  const names = new Map((workspaces.data ?? []).map((one) => [one.id, one.name ?? one.id]));
  const live = (keys.data ?? []).filter((key) => stateOf(key, now) !== 'revoked');
  const rows = live.filter((key) => {
    if (filter === 'unused') return isUnused(key, now);
    if (filter === 'forever') return key.expiresAt === null;
    if (filter === 'soon') return expiresSoon(key, now);
    return true;
  });
  // Only what is on screen: a filter must not leave hidden keys chosen.
  const picked = rows.filter((key) => chosen.has(key.id));
  const soon = live.filter((key) => expiresSoon(key, now));
  const done = () => {
    choose(new Set<string>());
    keys.reload();
  };
  const revoke = async (list: KeyInfo[]) => {
    await revokeChosen(server, list);
    done();
  };
  return (
    <>
      <Heading title={team ? t('Team keys') : t('API keys')}>
        {team ? (
          <>
            <Button size="sm" disabled={!picked.length} onClick={() => void revoke(picked)}>
              {t('Revoke selected ({count})…', { count: picked.length })}
            </Button>
            <Button
              size="sm"
              variant="danger"
              disabled={!live.length}
              onClick={async () => {
                if (await revokeEverything(server, live.length)) done();
              }}
            >
              {t('Revoke all…')}
            </Button>
          </>
        ) : (
          <Button
            size="sm"
            variant="primary"
            icon={Plus}
            onClick={async () => {
              if (await newKey(server)) done();
            }}
          >
            {t('New key…')}
          </Button>
        )}
      </Heading>
      {soon.length > 0 && (
        <Banner kind="warn">
          {t('{names} {count:expires|expire} within 7 days. Rotate to keep pipelines running.', {
            names: soon.map((key) => key.name).join(', '),
            count: soon.length,
          })}
        </Banner>
      )}
      {team ? (
        <div className={styles.filters}>
          <Segmented<Filter>
            label={t('Show')}
            value={filter}
            options={[
              { value: 'all', label: t('All§keys') },
              { value: 'unused', label: t('Unused for 90 days') },
              { value: 'forever', label: t('Never expire') },
              { value: 'soon', label: t('Expiring soon') },
            ]}
            onChange={setFilter}
          />
          <Policy server={server} />
        </div>
      ) : (
        <p className={styles.dim}>
          {t('Keys let pipelines and scripts use the server as you, with less than you can do.')}
        </p>
      )}
      <Answer from={keys}>
        {() =>
          rows.length === 0 ? (
            <p className={styles.dim}>
              {live.length ? t('No key matches.') : t('No API keys yet.')}
            </p>
          ) : (
            <KeyTable
              server={server}
              rows={rows}
              now={now}
              names={names}
              done={done}
              owners={team}
              me={me}
              chosen={chosen}
              choose={team ? choose : undefined}
            />
          )
        }
      </Answer>
    </>
  );
}
