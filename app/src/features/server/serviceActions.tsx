import { useState } from 'react';
import type { ServiceAccount } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { confirm, openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { CollectionSelect } from './CollectionSelect';
import { act } from './confirm';
import { Doing } from './Doing';
import { useRemote } from './remote';
import styles from './server.module.css';
import { roleName } from './words';

/** The name, for a new account, and the role. */
function AccountForm({
  server,
  account,
  close,
}: {
  server: string;
  account?: ServiceAccount;
  close: (saved?: ServiceAccount) => void;
}) {
  const workspaces = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
  const shared = (workspaces.data ?? []).filter((one) => one.canShare);
  const [name, setName] = useState('');
  const [role, setRole] = useState(account?.role || 'developer');
  const [picked, pick] = useState(account?.workspace ?? '');
  const [collection, setCollection] = useState(account?.root ?? '');
  const workspace = role === 'developer' ? undefined : picked || shared[0]?.id;
  // The server gives no admin role on a single collection.
  const narrows = workspace !== undefined && role !== 'admin';
  const root = (narrows && collection) || undefined;
  const ready =
    (account !== undefined || name.trim() !== '') && (role === 'developer' || !!workspace);
  const offered = shared.length || role !== 'developer' ? ['viewer', 'editor', 'admin'] : [];
  return (
    <Doing
      server={server}
      title={
        account ? t('Change the role of {name}', { name: account.name }) : t('New service account')
      }
      description={t(
        'An account for a pipeline. It has no password, only API keys, and stays when the person who made it leaves.',
      )}
      submitLabel={account ? t('Change role') : t('Create account')}
      ready={ready}
      work={() =>
        account
          ? call('remote.changeService', { server, service: account.id, role, workspace, root })
          : call('remote.addService', { server, name, role, workspace, root })
      }
      close={close}
    >
      {!account && (
        <TextField
          label={t('Account name')}
          data-first-focus
          placeholder={t('CI for Orders')}
          value={name}
          onChange={setName}
        />
      )}
      <div className={styles.field}>
        <span>{t('Role')}</span>
        <Select
          label={t('Role')}
          value={role}
          options={['developer', ...offered].map((value) => ({ value, label: roleName(value) }))}
          onChange={setRole}
        />
        <span className={styles.dim}>
          {role === 'developer'
            ? t('Reaches what any developer of the team reaches.')
            : root
              ? t('Reaches one collection only.')
              : t('Reaches one workspace only.')}
        </span>
      </div>
      {workspace !== undefined && (
        <div className={styles.field}>
          <span>{t('Workspace')}</span>
          <Select
            label={t('Workspace')}
            value={workspace}
            options={shared.map((one) => ({ value: one.id, label: one.name ?? one.id }))}
            onChange={(next) => {
              pick(next);
              setCollection('');
            }}
          />
          {narrows && (
            <CollectionSelect
              key={workspace}
              server={server}
              workspace={workspace}
              value={collection}
              onChange={setCollection}
            />
          )}
        </div>
      )}
    </Doing>
  );
}

const accountForm = (server: string, account?: ServiceAccount) =>
  openDialog<ServiceAccount>((close) => (
    <AccountForm server={server} account={account} close={close} />
  ));

export const addAccount = (server: string) => accountForm(server);
export const changeRole = (server: string, account: ServiceAccount) => accountForm(server, account);

function Rename({
  server,
  account,
  close,
}: {
  server: string;
  account: ServiceAccount;
  close: (saved?: ServiceAccount) => void;
}) {
  const [name, setName] = useState(account.name);
  return (
    <Doing
      server={server}
      title={t('Rename {name}', { name: account.name })}
      description={t('Its keys keep working.')}
      submitLabel={t('Rename')}
      ready={name.trim() !== ''}
      work={() => call('remote.changeService', { server, service: account.id, name })}
      close={close}
    >
      <TextField label={t('Account name')} data-first-focus value={name} onChange={setName} />
    </Doing>
  );
}

export const renameAccount = (server: string, account: ServiceAccount) =>
  openDialog<ServiceAccount>((close) => <Rename server={server} account={account} close={close} />);

/** Whether the server did it. */
export async function turnAccount(
  server: string,
  account: ServiceAccount,
  active: boolean,
): Promise<boolean> {
  const done = await act(server, t("Couldn't change the account"), () =>
    call('remote.changeService', { server, service: account.id, active }),
  );
  if (!done) return false;
  const name = account.name;
  toast(
    active
      ? t('{name} is on again. Its keys work.', { name })
      : t('{name} is off. Its keys are refused until it is turned on again.', { name }),
    { kind: 'ok' },
  );
  return true;
}

/** Whether the account was deleted. */
export async function removeAccount(server: string, account: ServiceAccount): Promise<boolean> {
  const agreed = await confirm({
    title: t('Delete the service account “{name}”?', { name: account.name }),
    message: t(
      "Its keys stop working at once. This can't be undone. The audit log keeps what it did.",
    ),
    confirmLabel: t('Delete account'),
    danger: true,
  });
  if (!agreed) return false;
  const done = await act(server, t("Couldn't delete the account"), () =>
    call('remote.removeService', { server, service: account.id }),
  );
  return done !== null;
}
