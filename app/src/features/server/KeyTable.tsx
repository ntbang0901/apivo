import type { KeyInfo } from '@/engine/api';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import { KeyBadge, KeyMenu } from './KeyParts';
import { actsName, expiresSoon, isUnused, scopeName, stateOf } from './keyWords';
import { Badge } from './Parts';
import { Row, Rows } from './Rows';
import styles from './server.module.css';
import { agoOr, dateOf } from './words';

interface Props {
  server: string;
  rows: KeyInfo[];
  now: number;
  /** Workspace names by ID. */
  names: Map<string, string>;
  /** Reads the list again. */
  done: () => Promise<unknown>;
  /** Whose the key is, beside its ending: for a list that mixes owners. */
  owners?: boolean;
  /** Whoever is reading a mixed list. Only the owner of a key rotates it. */
  me?: string;
  chosen?: ReadonlySet<string>;
  choose?: (next: ReadonlySet<string>) => void;
}

export function KeyTable({ server, rows, now, names, done, owners, me, chosen, choose }: Props) {
  const count = rows.filter((key) => chosen?.has(key.id)).length;
  return (
    <Rows
      items={rows}
      head={
        <>
          {choose && (
            <th className={styles.tick}>
              <Checkbox
                label={t('Select all')}
                hideLabel
                checked={count === rows.length}
                indeterminate={count > 0 && count < rows.length}
                onChange={() =>
                  choose(new Set(count === rows.length ? [] : rows.map((key) => key.id)))
                }
              />
            </th>
          )}
          <th>{t('Name')}</th>
          <th>{t('Permissions')}</th>
          <th>{t('Expires')}</th>
          <th>{t('Last used')}</th>
          <th aria-label={t('Actions')} />
        </>
      }
    >
      {(key, place) => (
        <Row key={key.id} name={key.name} place={place}>
          {choose && (
            <td className={styles.tick}>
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
          <td>
            <div className={styles.who}>
              <span>
                {key.expiresAt === null ? t('Never§expiry') : dateOf(key.expiresAt)}{' '}
                {expiresSoon(key, now) && <Badge kind="warn">{t('Soon')}</Badge>}
              </span>
              <span className={styles.dim}>
                {t('Created {date}', { date: dateOf(key.createdAt) })}
              </span>
            </div>
          </td>
          <td>
            <div className={styles.who}>
              <span>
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
            />
          </td>
        </Row>
      )}
    </Rows>
  );
}
