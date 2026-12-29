import { useState } from 'react';
import type { GitIdentity } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { ask, openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { refresh, useGit } from './state';

export async function addRemote(): Promise<void> {
  const current = useGit.getState().status?.remotes.find(({ name }) => name === 'origin');
  const url = await ask({
    title: current ? t('Change the remote URL') : t('Add a remote'),
    label: t('Repository URL, for example git@github.com:team/repo.git'),
    initial: current?.url ?? '',
    submitLabel: t('Save'),
  });
  // The shown address has the user name and password removed; saving it back as is would lose them.
  if (!url || url === current?.url) return;
  try {
    await call('git.addRemote', { url });
    useGit.setState({ problem: null });
    toast(t('Remote origin is set'), { kind: 'ok' });
  } catch (error) {
    toastError(t('Could not set the remote'), error);
  }
  void refresh();
}

/** The name and email git writes into each commit, set for this repository only. */
export async function setIdentity(): Promise<void> {
  const here = whileHere();
  // If it cannot be read, new values can still be typed.
  const now = await call('git.author').catch(() => ({ name: '', email: '' }));
  if (here()) await openDialog((close) => <IdentityDialog now={now} close={() => close()} />);
}

function IdentityDialog({ now, close }: { now: GitIdentity; close: () => void }) {
  const [name, setName] = useState(now.name);
  const [email, setEmail] = useState(now.email);
  const save = async () => {
    try {
      await call('git.identity', { name: name.trim(), email: email.trim() });
      useGit.setState({ problem: null });
      close();
    } catch (error) {
      toastError(t('Could not save name and email'), error);
    }
  };
  return (
    <Dialog
      title={t('Name and email on commits')}
      description={t("Set for this repository only; this machine's Git settings stay as they are.")}
      submitLabel={t('Save')}
      submitDisabled={!name.trim() || !email.trim()}
      onClose={close}
      onSubmit={() => void save()}
    >
      <TextField label={t('Name')} value={name} onChange={setName} autoFocus />
      <TextField label="Email" value={email} onChange={setEmail} />
    </Dialog>
  );
}
