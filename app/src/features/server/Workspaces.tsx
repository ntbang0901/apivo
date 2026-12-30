import { useState } from 'react';
import type { WorkspacePerson } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { act } from './confirm';
import { Answer, Badge, Heading } from './Parts';
import { useRemote } from './remote';
import styles from './server.module.css';
import { roleName } from './words';

export function Workspaces({ server }: { server: string }) {
  const found = useRemote(server, () => call('remote.workspaces', { server }));
  const [chosen, choose] = useState('');
  const mine = (found.data ?? []).filter((one) => one.canShare);
  const current = mine.find((one) => one.id === chosen) ?? mine[0];
  return (
    <>
      <Heading title={t('Workspace access')}>
        {current && (
          <Select
            label={t('Workspace')}
            value={current.id}
            options={mine.map((one) => ({ value: one.id, label: one.name ?? one.id }))}
            onChange={choose}
          />
        )}
      </Heading>
      <Answer from={found}>
        {() =>
          current ? (
            <People key={current.id} server={server} workspace={current.id} />
          ) : (
            <p className={styles.dim}>
              {t('No workspace whose access you can manage is on this server yet.')}
            </p>
          )
        }
      </Answer>
    </>
  );
}

function People({ server, workspace }: { server: string; workspace: string }) {
  const people = useRemote(`${server}/${workspace}`, () =>
    call('remote.people', { server, workspace }),
  );
  const [query, setQuery] = useState('');
  const set = async (one: WorkspacePerson, role: string) => {
    await act(server, t("Couldn't change the access"), () =>
      call('remote.setPerson', { server, workspace, member: one.id, role }),
    );
    people.reload();
  };
  return (
    <Answer from={people}>
      {({ audience, teamRole, people: list }) => {
        const wanted = query.trim().toLocaleLowerCase();
        const rows = list.filter((one) =>
          `${one.name} ${one.login}`.toLocaleLowerCase().includes(wanted),
        );
        return (
          <>
            <p className={styles.dim}>
              {audience !== 'team'
                ? t('Only the people with a role here can open it.')
                : teamRole === 'editor'
                  ? t('The whole team can also open and edit it.')
                  : t('The whole team can also open it, read only.')}
            </p>
            <div className={styles.filters}>
              <SearchField
                className={styles.search}
                label={t('Search people')}
                value={query}
                onChange={setQuery}
              />
            </div>
            <div className={styles.scroll}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    <th>{t('Name')}</th>
                    <th>{t('Role on this workspace')}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((one) => (
                    <tr key={one.id} aria-label={one.name}>
                      <td>
                        <div className={styles.who}>
                          <span>
                            {one.name} {one.service && <Badge kind="dim">{t('Service')}</Badge>}
                          </span>
                          <span className={styles.dim}>{one.login}</span>
                          {one.collections > 0 && (
                            <span className={styles.dim}>
                              {t('Also has a role on {count} {count:collection|collections} here', {
                                count: one.collections,
                              })}
                            </span>
                          )}
                        </div>
                      </td>
                      <td>
                        {one.everything ? (
                          // A role given here would change nothing for them.
                          <span className={styles.dim}>{t('Sees every workspace')}</span>
                        ) : (
                          <Select
                            size="sm"
                            label={t('Role of {name}', { name: one.name })}
                            value={one.role}
                            options={['', 'viewer', 'editor', 'admin'].map((value) => ({
                              value,
                              label: roleName(value),
                            }))}
                            onChange={(role) => {
                              if (role !== one.role) void set(one, role);
                            }}
                          />
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        );
      }}
    </Answer>
  );
}
