import { MoreHorizontal, Plus } from 'lucide-react';
import { useState } from 'react';
import type { ServiceAccount } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { KeyTable } from './KeyTable';
import { stateOf } from './keyWords';
import { newKey } from './NewKey';
import { Answer, Badge, Heading } from './Parts';
import { useRemote } from './remote';
import styles from './server.module.css';
import {
  addAccount,
  changeRole,
  removeAccount,
  renameAccount,
  turnAccount,
} from './serviceActions';
import { agoOr, roleName } from './words';

export function Services({ server }: { server: string }) {
  const accounts = useRemote(server, () => call('remote.services', { server }));
  const [open, show] = useState<string | null>(null);
  // Counted up to read the open account's keys again after one was made from its menu.
  const [made, setMade] = useState(0);
  const chosen = accounts.data?.find((one) => one.id === open);
  const newKeyFor = async (one: ServiceAccount) => {
    if (!(await newKey(server, one))) return;
    show(one.id);
    setMade((count) => count + 1);
    accounts.reload();
  };
  return (
    <>
      <Heading title={t('Service accounts')}>
        <Button
          size="sm"
          variant="primary"
          icon={Plus}
          onClick={async () => {
            if (await addAccount(server)) accounts.reload();
          }}
        >
          {t('New service account…')}
        </Button>
      </Heading>
      <p className={styles.dim}>
        {t(
          'An account for a pipeline. It has no password, only API keys, and stays when the person who made it leaves.',
        )}
      </p>
      <Answer from={accounts}>
        {(list) =>
          list.length === 0 ? (
            <p className={styles.dim}>{t('No service accounts yet.')}</p>
          ) : (
            <div className={styles.scroll}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    <th>{t('Name')}</th>
                    <th>{t('Role')}</th>
                    <th>{t('Keys§heading')}</th>
                    <th>{t('Last used')}</th>
                    <th aria-label={t('Actions')} />
                  </tr>
                </thead>
                <tbody>
                  {list.map((one) => (
                    <Row
                      key={one.id}
                      server={server}
                      one={one}
                      open={one.id === open}
                      show={() => show(one.id === open ? null : one.id)}
                      newKey={() => void newKeyFor(one)}
                      changed={accounts.reload}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          )
        }
      </Answer>
      {chosen && (
        <KeysOf
          key={`${chosen.id}/${made}`}
          server={server}
          account={chosen}
          add={() => void newKeyFor(chosen)}
          changed={accounts.reload}
        />
      )}
    </>
  );
}

function Row({
  server,
  one,
  open,
  show,
  newKey,
  changed,
}: {
  server: string;
  one: ServiceAccount;
  open: boolean;
  show: () => void;
  newKey: () => void;
  changed: () => void;
}) {
  const after = async (work: Promise<unknown>) => {
    await work;
    changed();
  };
  const entries: MenuEntry[] = [
    one.active && { label: t('New key…'), onSelect: newKey },
    { label: t('Rename…'), onSelect: () => void after(renameAccount(server, one)) },
    { label: t('Change role…'), onSelect: () => void after(changeRole(server, one)) },
    one.active
      ? { label: t('Turn off'), onSelect: () => void after(turnAccount(server, one, false)) }
      : { label: t('Turn on'), onSelect: () => void after(turnAccount(server, one, true)) },
    { label: t('Delete…'), danger: true, onSelect: () => void after(removeAccount(server, one)) },
  ];
  const where = one.workspaceName
    ? `${roleName(one.role)} · ${one.workspaceName}`
    : roleName(one.role);
  return (
    <tr aria-label={one.name}>
      <td>
        <div className={styles.who}>
          <span>
            {one.name} {!one.active && <Badge kind="dim">{t('Turned off')}</Badge>}
          </span>
        </div>
      </td>
      <td>{where}</td>
      <td className={styles.nowrap}>
        <Button size="sm" variant="ghost" aria-expanded={open} onClick={show}>
          {t('{count} {count:key|keys}', { count: one.keys })}
        </Button>
      </td>
      <td className={styles.nowrap}>{agoOr(one.usedAt, t('Never§time'))}</td>
      <td className={styles.end}>
        <Menu items={entries} align="end">
          <IconButton
            size="sm"
            icon={MoreHorizontal}
            label={t('Actions for {name}', { name: one.name })}
          />
        </Menu>
      </td>
    </tr>
  );
}

function KeysOf({
  server,
  account,
  add,
  changed,
}: {
  server: string;
  account: ServiceAccount;
  add: () => void;
  changed: () => void;
}) {
  const keys = useRemote(`${server}/${account.id}`, () =>
    call('remote.serviceKeys', { server, service: account.id }),
  );
  const workspaces = useRemote(server, () => call('remote.workspaces', { server }));
  const now = useToday();
  const names = new Map((workspaces.data ?? []).map((one) => [one.id, one.name ?? one.id]));
  const title = t('Keys of {name}', { name: account.name });
  return (
    <section className={styles.section} aria-label={title}>
      <div className={styles.heading}>
        <h3 className={styles.subtitle}>{title}</h3>
        <Button size="sm" icon={Plus} disabled={!account.active} onClick={add}>
          {t('New key…')}
        </Button>
      </div>
      {!account.active && (
        <Banner kind="warn">{t('This account is off, so its keys are refused.')}</Banner>
      )}
      <Answer from={keys}>
        {(list) => {
          const rows = list.filter((key) => stateOf(key, now) !== 'revoked');
          return rows.length === 0 ? (
            <p className={styles.dim}>{t('No API keys yet.')}</p>
          ) : (
            <KeyTable
              server={server}
              rows={rows}
              now={now}
              names={names}
              done={() => {
                keys.reload();
                changed();
              }}
            />
          );
        }}
      </Answer>
    </section>
  );
}
