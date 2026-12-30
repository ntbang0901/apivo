import { Copy, MoreHorizontal, UserPlus } from 'lucide-react';
import { LINK_SCHEME } from '@/brand/name';
import type { MemberInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { Segmented } from '@/ui/Toggle';
import { addMember } from './AddMember';
import { newCode, setRole, turnOff, turnOn } from './memberActions';
import { Answer, Badge, Find, Heading, Nothing } from './Parts';
import { RoleSelect } from './RoleSelect';
import { Row, Rows, useRowWork } from './Rows';
import { useRemote, useServers } from './remote';
import styles from './server.module.css';
import { roleName, seenWords } from './words';

type Shown = 'joined' | 'invited';

export function Members({ server }: { server: string }) {
  const members = useRemote(`${server}/members`, () => call('remote.members', { server }));
  const known = useServers()?.find((one) => one.id === server);
  const [shown, setShown] = useHeld<Shown>('members shown', 'joined');
  const [query, setQuery] = useHeld('members query', '');
  const [role, setRoleFilter] = useHeld('members role', '');
  const copyLink = () => {
    if (!known) return;
    const pin = known.pin ? `&cert=sha256:${known.pin}` : '';
    const at = known.address.replace(/\/$/, '');
    void copyText(`${LINK_SCHEME}://server?at=${at}${pin}`, t('Copied the invite link'));
  };
  const clear = () => {
    setQuery('');
    setRoleFilter('');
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
            if (!(await addMember(server, members.data?.canAdd ?? []))) return;
            // Where the new person is, whatever was being looked at.
            clear();
            setShown('invited');
            void members.reload();
          }}
        >
          {t('Add member…')}
        </Button>
      </Heading>
      <Answer from={members}>
        {() => (
          <>
            {/* Not before the answer: the counts would push the rest of the row aside as they came. */}
            <div className={styles.filters}>
              <Segmented<Shown>
                label={t('Which accounts')}
                value={shown}
                options={[
                  {
                    value: 'joined',
                    label: t('Members ({count})', { count: people.length - invited.length }),
                  },
                  { value: 'invited', label: t('Invited ({count})', { count: invited.length }) },
                ]}
                onChange={setShown}
              />
              <Find label={t('Search members')} value={query} onChange={setQuery} />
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
            {rows.length === 0 ? (
              <Nothing clear={(query !== '' || role !== '') && clear}>
                {query || role
                  ? t('No one matches.')
                  : shown === 'invited'
                    ? t('No invitations are waiting.')
                    : t('No members yet. Add the people of your team.')}
              </Nothing>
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
                  <Row key={one.id} name={one.name} place={place}>
                    <Cells server={server} one={one} changed={members.reload} />
                  </Row>
                )}
              </Rows>
            )}
          </>
        )}
      </Answer>
    </>
  );
}

function Cells({
  server,
  one,
  changed,
}: {
  server: string;
  one: MemberInfo;
  changed: () => Promise<void>;
}) {
  const run = useRowWork();
  const then = (work: () => Promise<unknown>) => () =>
    run(async () => {
      await work();
      await changed();
    });
  const invited = one.active && !one.joined;
  const entries: MenuEntry[] = [
    one.canReset && {
      label: invited ? t('New one-time code…') : t('Reset password…'),
      onSelect: then(() => newCode(server, one)),
    },
    one.canTurnOff &&
      one.active && {
        label: invited ? t('Revoke invitation…') : t('Turn off account…'),
        danger: true,
        onSelect: then(() => turnOff(server, one)),
      },
    one.canTurnOff &&
      !one.active && {
        label: t('Turn account back on'),
        onSelect: then(() => turnOn(server, one)),
      },
  ];
  return (
    <>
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
          <RoleSelect
            name={one.name}
            role={one.role}
            roles={one.canGive}
            change={async (role) => {
              await setRole(server, one, role);
              await changed();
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
    </>
  );
}

function Status({ one }: { one: MemberInfo }) {
  if (!one.active) return <Badge kind="dim">{t('Turned off')}</Badge>;
  if (!one.joined) return <Badge kind="warn">{t('Invited')}</Badge>;
  if (one.online) return <Badge kind="ok">{t('Online')}</Badge>;
  return <span className={styles.dim}>{seenWords(one.seen)}</span>;
}
