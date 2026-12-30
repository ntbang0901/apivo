import { useRef, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { Outcome } from './Outcome';
import { remoteKind } from './remote';
import styles from './server.module.css';

function ConfirmPassword({ server, close }: { server: string; close: (done?: boolean) => void }) {
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      await call('remote.confirm', { server, password });
      close(true);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
      // Usually a mistyped password: selected, retyping is all it takes.
      field.current?.select();
      field.current?.focus();
    }
  };
  return (
    <Dialog
      title={t('Confirm your password')}
      description={t('The server asks for it again before a change like this.')}
      size="sm"
      submitLabel={t('Confirm')}
      submitDisabled={!password}
      busy={busy}
      waiting={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        <TextField
          label={t('Password')}
          type="password"
          ref={field}
          data-first-focus
          value={password}
          onChange={setPassword}
        />
        <Outcome failure={failure} />
      </div>
    </Dialog>
  );
}

/**
 * Runs `work`, asking for the password on the spot when the server wants it and then carrying on,
 * so nothing has to be done twice. `null` when the person changes their mind.
 */
export async function guarded<T>(
  server: string,
  work: () => Promise<T>,
): Promise<{ value: T } | null> {
  try {
    return { value: await work() };
  } catch (error) {
    if (remoteKind(error) !== 'confirm') throw error;
    const done = await openDialog<boolean>((close) => (
      <ConfirmPassword server={server} close={close} />
    ));
    return done ? { value: await work() } : null;
  }
}

/** Like `guarded`, saying what went wrong in the corner. */
export async function act<T>(
  server: string,
  problem: string,
  work: () => Promise<T>,
): Promise<{ value: T } | null> {
  try {
    return await guarded(server, work);
  } catch (error) {
    toastError(problem, error);
    return null;
  }
}
