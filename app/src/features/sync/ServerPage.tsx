import { Plus } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import type { ServerView, SyncListen } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { openServer } from '@/features/parts/openServer';
import { openChangePassword } from '@/features/parts/PasswordDialog';
import { useFitsSearch } from '@/features/parts/settingSearch';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { openConnect, openSignIn } from './ConnectDialog';
import styles from './sync.module.css';

function useServers() {
  const [list, setList] = useState<ServerView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const read = useCallback(() => {
    call('remote.list')
      .then((found) => {
        setList(found);
        setProblem(null);
      })
      .catch((error) => setProblem(errorMessage(error)));
  }, []);
  useEffect(() => {
    read();
    return onEngine('remotesChanged', read);
  }, [read]);
  return { list, problem };
}

async function forget(server: ServerView): Promise<void> {
  const agreed = await confirm({
    title: t('Remove server “{name}”?', { name: server.name }),
    message: server.workspaces.length
      ? t('{names} will stop syncing. Files on this machine stay as they are.', {
          names: server.workspaces.join(', '),
        })
      : t('Sign out and remove the server from this machine.'),
    confirmLabel: t('Remove server'),
    danger: true,
  });
  if (agreed)
    await attempt(t("Couldn't remove the server"), () =>
      call('remote.forget', { server: server.id }),
    );
}

function Server({ server }: { server: ServerView }) {
  const { address, pin, account, workspaces } = server;
  const signOut = () =>
    attempt(t("Couldn't sign out"), () => call('remote.signOut', { server: server.id }));
  return (
    <li className={styles.server} aria-label={server.name}>
      <div className={styles.words}>
        <strong>{server.name}</strong>
        <span className={styles.address}>{address}</span>
        <span className={styles.dim}>
          {account ? t('Signed in as {name}', { name: account.login }) : t('Signed out')}
          {workspaces.length > 0 && ` · ${workspaces.join(', ')}`}
        </span>
      </div>
      <div className={styles.buttons}>
        {account ? (
          <>
            <Button size="sm" variant="primary" onClick={() => openServer(server.id)}>
              {t('Manage')}
            </Button>
            <Button size="sm" onClick={() => void openChangePassword(server)}>
              {t('Change password…')}
            </Button>
            <Button size="sm" onClick={() => void signOut()}>
              {t('Sign out')}
            </Button>
          </>
        ) : (
          <Button
            size="sm"
            onClick={() => void openSignIn({ server: server.id, address, pin, login: '' })}
          >
            {t('Sign in')}
          </Button>
        )}
        <Button size="sm" variant="ghost" onClick={() => void forget(server)}>
          {t('Remove…')}
        </Button>
      </div>
    </li>
  );
}

export const listenRow = () => t('Connection mode');
const serversRow = () => t('Sync servers');

export function ServerPage() {
  const showsServers = useFitsSearch(serversRow(), 'server');
  const showsListen = useFitsSearch(listenRow(), 'server');
  return (
    <>
      {showsServers && <Servers />}
      {showsListen && <Listen />}
    </>
  );
}

function Servers() {
  const { list, problem } = useServers();
  return (
    <div data-setting={serversRow()} className={styles.page}>
      {problem && <Banner kind="error">{problem}</Banner>}
      {list?.length === 0 && <p className={styles.dim}>{t('No servers yet.')}</p>}
      <ul className={styles.servers}>
        {list?.map((server) => (
          <Server key={server.id} server={server} />
        ))}
      </ul>
      <Button icon={Plus} onClick={() => void openConnect()}>
        {t('Add server…')}
      </Button>
    </div>
  );
}

function Listen() {
  const listen = useSettings((settings) => settings.syncListen);
  return (
    <div data-setting={listenRow()} className={styles.setting}>
      <div className={styles.words}>
        {listenRow()}
        <span className={styles.hint}>
          {listen === 'auto'
            ? t('Get changes as soon as they happen.')
            : t('Check every 30 seconds. Use this if your network drops long-lived connections.')}
        </span>
      </div>
      <Segmented<SyncListen>
        size="md"
        label={listenRow()}
        value={listen}
        options={[
          { value: 'auto', label: t('Automatic') },
          { value: 'poll', label: t('Polling only') },
        ]}
        onChange={(syncListen) => changeSettings({ syncListen })}
      />
    </div>
  );
}
