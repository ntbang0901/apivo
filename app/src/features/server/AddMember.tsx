import { useState } from 'react';
import type { Invitation } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { guarded } from './confirm';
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
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      const added = await guarded(server, () =>
        call('remote.addMember', { server, login, name: name.trim() || undefined, role }),
      );
      if (added) close(added.value);
      else setBusy(false);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Add member')}
      description={t('You get a one-time code to send them. They choose their own password.')}
      size="md"
      submitLabel={t('Add member')}
      submitDisabled={!login.trim()}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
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
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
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
