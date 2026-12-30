import type { KeyInfo } from '@/engine/api';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import { KeyBadge, KeyMenu } from './KeyParts';
import { revokeChosen } from './keyActions';
import { actsName, expiresSoon, isUnused, scopeName, stateOf } from './keyWords';
import { Badge } from './Parts';
import styles from './server.module.css';
import { agoOr, dateOf } from './words';

interface Props {
  server: string;
  rows: KeyInfo[];
  now: number;
  /** Workspace names by ID. */
  names: Map<string, string>;
  done: () => void;
  /** Whose the key is, beside its ending: for a list that mixes owners. */
  owners?: boolean;
  /** Whoever is reading a mixed list. Only the owner of a key rotates it. */
  me?: string;
  chosen?: ReadonlySet<string>;
  choose?: (next: ReadonlySet<string>) => void;
}

export function KeyTable({ server, rows, now, names, done, owners, me, chosen, choose }: Props) {
  const revoke = async (list: KeyInfo[]) => {
    await revokeChosen(server, list);
    done();
  };
  return (
    <div className={styles.scroll}>
      <table className={styles.table}>
        <thead>
          <tr>
            {choose && <th aria-label={t('Selected')} />}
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
              {choose && (
                <td>
                  <Checkbox
                    label={t('Select {name}', { name: key.name })}
                    hideLabel
                    checked={chosen?.has(key.id) ?? false}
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
                    {owners ? `${key.accountName} · …${key.hint}` : `…${key.hint}`}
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
                <KeyMenu
                  server={server}
                  item={key}
                  now={now}
                  mayRotate={!owners || key.service || key.account === me}
                  done={done}
                  revoke={revoke}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
