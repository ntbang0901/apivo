import { useState } from 'react';
import type { Invitation } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { Doing } from './Doing';
import { showInvitation } from './Invite';
import styles from './server.module.css';
import { roleName } from './words';

interface Props {
  server: string;
  roles: string[];
  close: (added?: Invitation) => void;
}

function AddMember({ server, roles, close }: Props) {
  const [login, setLogin] = useState('');
  const [name, setName] = useState('');
  const [role, setRole] = useState(roles[0] ?? 'developer');
  return (
    <Doing
      server={server}
      title={t('Add member')}
      description={t('You get a one-time code to send them. They choose their own password.')}
      submitLabel={t('Add member')}
      ready={login.trim() !== ''}
      work={() => call('remote.addMember', { server, login, name: name.trim() || undefined, role })}
      close={close}
    >
      <TextField label={t('Username')} data-first-focus value={login} onChange={setLogin} />
      <TextField
        label={t('Full name')}
        hint={t('Shown beside their changes. Left empty, the username is used.')}
        value={name}
        onChange={setName}
      />
      <div className={styles.field}>
        <span>{t('Role')}</span>
        <Select
          label={t('Role')}
          value={role}
          options={roles.map((value) => ({ value, label: roleName(value) }))}
          onChange={setRole}
        />
      </div>
    </Doing>
  );
}

export async function addMember(server: string, roles: string[]): Promise<boolean> {
  const added = await openDialog<Invitation>((close) => (
    <AddMember server={server} roles={roles} close={close} />
  ));
  if (!added) return false;
  void showInvitation(added);
  return true;
}
