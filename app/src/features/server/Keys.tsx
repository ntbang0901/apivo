import { Plus } from 'lucide-react';
import { useState } from 'react';
import type { KeyInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { Policy } from './KeyParts';
import { KeyTable } from './KeyTable';
import { revokeChosen, revokeEverything } from './keyActions';
import { expiresSoon, isUnused, stateOf } from './keyWords';
import { newKey } from './NewKey';
import { Answer, Find, Heading, Nothing } from './Parts';
import { useRemote, useServers } from './remote';
import styles from './server.module.css';

type Filter = 'all' | 'unused' | 'forever' | 'soon';

export function Keys({
  server,
  team,
  changed,
}: {
  server: string;
  team: boolean;
  /** Told after a key was made, changed or revoked. */
  changed?: () => void;
}) {
  const keys = useRemote(`${server}/keys${team ? '/team' : ''}`, () =>
    call('remote.keys', { server, team }),
  );
  const workspaces = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
  const me = useServers()?.find((one) => one.id === server)?.account?.id;
  const now = useToday();
  const [filter, setFilter] = useHeld<Filter>('keys shown', 'all');
  const [query, setQuery] = useHeld('keys query', '');
  const [chosen, choose] = useState<ReadonlySet<string>>(new Set());
  const [revoking, setRevoking] = useState(false);
  const names = new Map((workspaces.data ?? []).map((one) => [one.id, one.name ?? one.id]));
  const live = (keys.data ?? []).filter((key) => stateOf(key, now) !== 'revoked');
  const wanted = query.trim().toLocaleLowerCase();
  // Only the list of the team has the fields that narrow it down.
  const rows = !team
    ? live
    : live.filter((key) => {
        if (!`${key.name} ${key.accountName} ${key.hint}`.toLocaleLowerCase().includes(wanted)) {
          return false;
        }
        if (filter === 'unused') return isUnused(key, now);
        if (filter === 'forever') return key.expiresAt === null;
        if (filter === 'soon') return expiresSoon(key, now);
        return true;
      });
  // Only what is on screen: a filter must not leave hidden keys chosen.
  const picked = rows.filter((key) => chosen.has(key.id));
  // The tab already has a line about one's own.
  const soon = team ? live.filter((key) => key.account !== me && expiresSoon(key, now)) : [];
  const done = async () => {
    await keys.reload();
    changed?.();
  };
  const revoke = async (list: KeyInfo[]) => {
    try {
      if (!(await revokeChosen(server, list, () => setRevoking(true)))) return;
      choose(new Set<string>());
      await done();
    } finally {
      setRevoking(false);
    }
  };
  return (
    <>
      <Heading title={team ? t('Team keys') : t('API keys')}>
        {team ? (
          <>
            <Button
              size="sm"
              disabled={!picked.length}
              busy={revoking}
              onClick={() => void revoke(picked)}
            >
              {t('Revoke selected ({count})…', { count: picked.length })}
            </Button>
            <Button
              size="sm"
              variant="danger"
              disabled={!live.length}
              onClick={async () => {
                if (!(await revokeEverything(server, live.length))) return;
                choose(new Set<string>());
                void done();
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
              if (await newKey(server)) void done();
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
          <Find label={t('Search keys')} value={query} onChange={setQuery} />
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
            <Nothing
              clear={
                live.length > 0 &&
                (() => {
                  setFilter('all');
                  setQuery('');
                })
              }
            >
              {live.length ? t('No key matches.') : t('No API keys yet.')}
            </Nothing>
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
