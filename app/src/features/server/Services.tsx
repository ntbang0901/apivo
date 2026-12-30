import { ChevronDown, ChevronRight, MoreHorizontal, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { ServiceAccount } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { KeyTable } from './KeyTable';
import { stateOf } from './keyWords';
import { newKey } from './NewKey';
import { Answer, Badge, Heading } from './Parts';
import { Row, Rows, useRowWork } from './Rows';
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
  const accounts = useRemote(`${server}/services`, () => call('remote.services', { server }));
  const [open, show] = useHeld<string | null>('service open', null);
  // Counted up to read the open account's keys again after one was made from its menu.
  const [made, setMade] = useState(0);
  const chosen = accounts.data?.find((one) => one.id === open);
  const newKeyFor = async (one: ServiceAccount) => {
    if (!(await newKey(server, one))) return;
    show(one.id);
    setMade((count) => count + 1);
    await accounts.reload();
  };
  return (
    <>
      <Heading title={t('Service accounts')}>
        <Button
          size="sm"
          variant="primary"
          icon={Plus}
          onClick={async () => {
            if (await addAccount(server)) void accounts.reload();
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
            <Rows
              items={list}
              head={
                <>
                  <th>{t('Name')}</th>
                  <th>{t('Role')}</th>
                  <th>{t('Keys§heading')}</th>
                  <th>{t('Last used')}</th>
                  <th aria-label={t('Actions')} />
                </>
              }
            >
              {(one, place) => (
                <Row key={one.id} name={one.name} place={place}>
                  <Cells
                    server={server}
                    one={one}
                    open={one.id === open}
                    show={() => show(one.id === open ? null : one.id)}
                    newKey={() => newKeyFor(one)}
                    changed={accounts.reload}
                  />
                </Row>
              )}
            </Rows>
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

function Cells({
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
  newKey: () => Promise<void>;
  changed: () => Promise<void>;
}) {
  const run = useRowWork();
  const then = (work: () => Promise<unknown>) => () =>
    run(async () => {
      if (await work()) await changed();
    });
  const entries: MenuEntry[] = [
    one.active && { label: t('New key…'), onSelect: () => run(newKey) },
    { label: t('Rename…'), onSelect: then(() => renameAccount(server, one)) },
    { label: t('Change role…'), onSelect: then(() => changeRole(server, one)) },
    one.active
      ? { label: t('Turn off'), onSelect: then(() => turnAccount(server, one, false)) }
      : { label: t('Turn on'), onSelect: then(() => turnAccount(server, one, true)) },
    { label: t('Delete…'), danger: true, onSelect: then(() => removeAccount(server, one)) },
  ];
  const where = [roleName(one.role), one.workspaceName, one.rootName].filter(Boolean).join(' · ');
  return (
    <>
      <td>
        <div className={styles.who}>
          <span>
            {one.name} {!one.active && <Badge kind="dim">{t('Turned off')}</Badge>}
          </span>
        </div>
      </td>
      <td>{where}</td>
      <td className={`${styles.nowrap} ${styles.pull}`}>
        <Button
          size="sm"
          variant="ghost"
          icon={open ? ChevronDown : ChevronRight}
          aria-expanded={open}
          onClick={show}
        >
          {t('{count} {count:key|keys}', { count: one.keys })}
        </Button>
      </td>
      <td>{agoOr(one.usedAt, t('Never§time'))}</td>
      <td className={styles.end}>
        <Menu items={entries} align="end">
          <IconButton
            size="sm"
            icon={MoreHorizontal}
            label={t('Actions for {name}', { name: one.name })}
          />
        </Menu>
      </td>
    </>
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
  changed: () => Promise<void>;
}) {
  const keys = useRemote(`${server}/keys/of/${account.id}`, () =>
    call('remote.serviceKeys', { server, service: account.id }),
  );
  const workspaces = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
  const now = useToday();
  const names = new Map((workspaces.data ?? []).map((one) => [one.id, one.name ?? one.id]));
  const box = useRef<HTMLElement>(null);
  // Below a long list it would open out of sight, as if the press had done nothing.
  const isRead = keys.data !== undefined || keys.problem !== null;
  useEffect(() => {
    if (isRead) box.current?.scrollIntoView?.({ block: 'nearest' });
  }, [isRead]);
  const title = t('Keys of {name}', { name: account.name });
  return (
    <section ref={box} className={styles.section} aria-label={title}>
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
              done={() => Promise.all([keys.reload(), changed()])}
            />
          );
        }}
      </Answer>
    </section>
  );
}
