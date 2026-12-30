import { Plus } from 'lucide-react';
import { useState } from 'react';
import type { KeyInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Checkbox, Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { act } from './confirm';
import { KeyBadge, KeyMenu, Policy } from './KeyParts';
import { revokeEverything } from './keyActions';
import { actsName, expiresSoon, isUnused, scopeName, stateOf } from './keyWords';
import { newKey } from './NewKey';
import { Answer, Badge, Heading } from './Parts';
import { useRemote } from './remote';
import styles from './server.module.css';
import { agoOr, dateOf } from './words';

type Filter = 'all' | 'unused' | 'forever' | 'soon';

export function Keys({ server, team }: { server: string; team: boolean }) {
  const keys = useRemote(`${server}/${team}`, () => call('remote.keys', { server, team }));
  const workspaces = useRemote(server, () => call('remote.workspaces', { server }));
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
    const [only] = list;
    const agreed = await confirm({
      title:
        list.length === 1 && only
          ? t('Revoke the key “{name}”?', { name: only.name })
          : t('Revoke {count} keys?', { count: list.length }),
      message: t("Whatever uses it is refused from the next call on. This can't be undone."),
      confirmLabel: list.length === 1 ? t('Revoke key') : t('Revoke keys'),
      danger: true,
    });
    if (!agreed) return;
    const ids = list.map((key) => key.id);
    const revoked = await act(server, t("Couldn't revoke"), () =>
      call('remote.revokeKeys', { server, ids, all: false, confirm: '' }),
    );
    if (revoked) {
      const count = revoked.value.revoked;
      toast(t('Revoked {count} {count:key|keys}', { count }), { kind: 'ok' });
    }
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
            <div className={styles.scroll}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    {team && <th aria-label={t('Selected')} />}
                    <th>{t('Name')}</th>
                    <th>{t('Permissions')}</th>
                    <th>{t('Expires')}</th>
                    <th>{t('Last used')}</th>
                    <th aria-label={t('Actions')} />
                  </tr>
                </thead>
                <tbody>
                  {rows.map((key) => (
                    <tr key={key.id} aria-label={key.name}>
                      {team && (
                        <td>
                          <Checkbox
                            label={t('Select {name}', { name: key.name })}
                            hideLabel
                            checked={chosen.has(key.id)}
                            onChange={(checked) => {
                              const next = new Set(chosen);
                              if (checked) next.add(key.id);
                              else next.delete(key.id);
                              choose(next);
                            }}
                          />
                        </td>
                      )}
                      <td>
                        <div className={styles.who}>
                          <span>
                            {key.name} <KeyBadge state={stateOf(key, now)} />
                          </span>
                          <span className={styles.dim}>
                            {team ? `${key.accountName} · …${key.hint}` : `…${key.hint}`}
                          </span>
                        </div>
                      </td>
                      <td>
                        <div className={styles.who}>
                          <span>{actsName(key.limits.acts)}</span>
                          <span className={styles.dim}>{scopeName(key.limits, names)}</span>
                        </div>
                      </td>
                      <td className={styles.nowrap}>
                        {key.expiresAt === null ? t('Never§expiry') : dateOf(key.expiresAt)}{' '}
                        {expiresSoon(key, now) && <Badge kind="warn">{t('Soon')}</Badge>}
                      </td>
                      <td>
                        <div className={styles.who}>
                          <span className={styles.nowrap}>
                            {agoOr(key.usedAt, t('Never§time'))}{' '}
                            {isUnused(key, now) && <Badge kind="warn">{t('90+ days')}</Badge>}
                          </span>
                          <span className={styles.dim}>{key.usedIp}</span>
                        </div>
                      </td>
                      <td className={styles.end}>
                        <KeyMenu server={server} item={key} now={now} done={done} revoke={revoke} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )
        }
      </Answer>
    </>
  );
}
