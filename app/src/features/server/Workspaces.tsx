import type { WorkspacePerson } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { Select } from '@/ui/Select';
import { act } from './confirm';
import { Answer, Badge, Find, Heading, Nothing } from './Parts';
import { RoleSelect } from './RoleSelect';
import { Row, Rows } from './Rows';
import { useRemote } from './remote';
import styles from './server.module.css';

export function Workspaces({ server }: { server: string }) {
  const found = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
  const [chosen, choose] = useHeld('access workspace', '');
  const mine = (found.data ?? []).filter((one) => one.canShare);
  const current = mine.find((one) => one.id === chosen) ?? mine[0];
  return (
    <>
      <Heading title={t('Workspace access')}>
        {current && (
          <Select
            size="sm"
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
  const people = useRemote(`${server}/people/${workspace}`, () =>
    call('remote.people', { server, workspace }),
  );
  const [query, setQuery] = useHeld('access query', '');
  const set = async (one: WorkspacePerson, role: string) => {
    await act(server, t("Couldn't change the access"), () =>
      call('remote.setPerson', { server, workspace, member: one.id, role }),
    );
    await people.reload();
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
              <Find label={t('Search people')} value={query} onChange={setQuery} />
            </div>
            {rows.length === 0 && (
              <Nothing clear={() => setQuery('')}>{t('No one matches.')}</Nothing>
            )}
            {rows.length > 0 && (
              <Rows
                items={rows}
                head={
                  <>
                    <th>{t('Name')}</th>
                    <th>{t('Role on this workspace')}</th>
                  </>
                }
              >
                {(one, place) => (
                  <Row key={one.id} name={one.name} place={place}>
                    <td>
                      <div className={styles.who}>
                        <span>
                          {one.name}{' '}
                          {one.service && <Badge kind="dim">{t('Service§account')}</Badge>}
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
                        <RoleSelect
                          name={one.name}
                          role={one.role}
                          roles={['', 'viewer', 'editor', 'admin']}
                          change={(role) => set(one, role)}
                        />
                      )}
                    </td>
                  </Row>
                )}
              </Rows>
            )}
          </>
        );
      }}
    </Answer>
  );
}
