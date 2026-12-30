import { Copy, MoreHorizontal, UserPlus } from 'lucide-react';
import { useState } from 'react';
import { LINK_SCHEME } from '@/brand/name';
import type { MemberInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { addMember } from './AddMember';
import { newCode, setRole, turnOff, turnOn } from './memberActions';
import { Answer, Badge, Heading } from './Parts';
import { type RowPlace, Rows } from './Rows';
import { useRemote, useServers } from './remote';
import styles from './server.module.css';
import { agoOr, roleName } from './words';

type Shown = 'joined' | 'invited';

export function Members({ server }: { server: string }) {
  const members = useRemote(server, () => call('remote.members', { server }));
  const known = useServers()?.find((one) => one.id === server);
  const [shown, setShown] = useState<Shown>('joined');
  const [query, setQuery] = useState('');
  const [role, setRoleFilter] = useState('');
  const copyLink = () => {
    if (!known) return;
    const pin = known.pin ? `&cert=sha256:${known.pin}` : '';
    const at = known.address.replace(/\/$/, '');
    void copyText(`${LINK_SCHEME}://server?at=${at}${pin}`, t('Copied the invite link'));
  };
  const people = members.data?.people ?? [];
  const invited = people.filter((one) => one.active && !one.joined);
  const wanted = query.trim().toLocaleLowerCase();
  const rows = people.filter(
    (one) =>
      (one.active && !one.joined) === (shown === 'invited') &&
      (!role || one.role === role) &&
      `${one.name} ${one.login}`.toLocaleLowerCase().includes(wanted),
  );
  return (
    <>
      <Heading title={t('Members')}>
        <Button size="sm" icon={Copy} onClick={copyLink}>
          {t('Copy invite link')}
        </Button>
        <Button
          size="sm"
          variant="primary"
          icon={UserPlus}
          disabled={!members.data?.canAdd.length}
          onClick={async () => {
            if (await addMember(server, members.data?.canAdd ?? [])) members.reload();
          }}
        >
          {t('Add member…')}
        </Button>
      </Heading>
      <div className={styles.filters}>
        <Segmented<Shown>
          label={t('Which accounts')}
          value={shown}
          options={[
            {
              value: 'joined',
              // Without an answer, "0" would claim nobody is there.
              label: members.data
                ? t('Members ({count})', { count: people.length - invited.length })
                : t('Members'),
            },
            {
              value: 'invited',
              label: members.data
                ? t('Invited ({count})', { count: invited.length })
                : t('Invited'),
            },
          ]}
          onChange={setShown}
        />
        <SearchField
          className={styles.search}
          label={t('Search members')}
          value={query}
          onChange={setQuery}
        />
        <Select
          size="sm"
          label={t('Filter by role')}
          value={role}
          options={['', 'owner', 'teamManager', 'admin', 'developer'].map((value) => ({
            value,
            label: value ? roleName(value) : t('All roles'),
          }))}
          onChange={setRoleFilter}
        />
      </div>
      <Answer from={members}>
        {() =>
          rows.length === 0 ? (
            <p className={styles.dim}>
              {query || role
                ? t('No one matches.')
                : shown === 'invited'
                  ? t('No invitations are waiting.')
                  : t('No members yet. Add the people of your team.')}
            </p>
          ) : (
            <Rows
              items={rows}
              head={
                <>
                  <th>{t('Name')}</th>
                  <th>{t('Role')}</th>
                  <th>{t('Status§member')}</th>
                  <th className={styles.end}>{t('Devices')}</th>
                  <th aria-label={t('Actions')} />
                </>
              }
            >
              {(one, place) => (
                <Row
                  key={one.id}
                  server={server}
                  one={one}
                  place={place}
                  changed={members.reload}
                />
              )}
            </Rows>
          )
        }
      </Answer>
    </>
  );
}

function Row({
  server,
  one,
  place,
  changed,
}: {
  server: string;
  one: MemberInfo;
  place: RowPlace;
  changed: () => void;
}) {
  const after = async (work: Promise<unknown>) => {
    await work;
    changed();
  };
  const invited = one.active && !one.joined;
  const entries: MenuEntry[] = [
    one.canReset && {
      label: invited ? t('New one-time code…') : t('Reset password…'),
      onSelect: () => void after(newCode(server, one)),
    },
    one.canTurnOff &&
      one.active && {
        label: invited ? t('Revoke invitation…') : t('Turn off account…'),
        danger: true,
        onSelect: () => void after(turnOff(server, one)),
      },
    one.canTurnOff &&
      !one.active && {
        label: t('Turn account back on'),
        onSelect: () => void after(turnOn(server, one)),
      },
  ];
  return (
    <tr aria-label={one.name} {...place}>
      <td>
        <div className={styles.who}>
          <span>
            {one.name} {one.you && <Badge kind="dim">{t('You')}</Badge>}
          </span>
          <span className={styles.dim}>{one.login}</span>
        </div>
      </td>
      <td className={styles.nowrap}>
        {one.canGive.length ? (
          <Select
            size="sm"
            label={t('Role of {name}', { name: one.name })}
            value={one.role}
            options={one.canGive.map((value) => ({ value, label: roleName(value) }))}
            display={roleName(one.role)}
            onChange={(role) => {
              if (role !== one.role) void after(setRole(server, one, role));
            }}
          />
        ) : (
          roleName(one.role)
        )}
      </td>
      <td className={styles.nowrap}>
        <Status one={one} />
      </td>
      <td className={styles.end}>{one.devices}</td>
      <td className={styles.end}>
        {entries.some(Boolean) && (
          <Menu items={entries} align="end">
            <IconButton
              size="sm"
              icon={MoreHorizontal}
              label={t('Actions for {name}', { name: one.name })}
            />
          </Menu>
        )}
      </td>
    </tr>
  );
}

function Status({ one }: { one: MemberInfo }) {
  if (!one.active) return <Badge kind="dim">{t('Turned off')}</Badge>;
  if (!one.joined) return <Badge kind="warn">{t('Invited')}</Badge>;
  if (one.online) return <Badge kind="ok">{t('Online')}</Badge>;
  return (
    <span className={styles.dim}>
      {one.seen === null ? t('Never seen') : t('Seen {when}', { when: agoOr(one.seen, '') })}
    </span>
  );
}
