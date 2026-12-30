import { type ReactNode, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './sync.module.css';

/** The server's own minimum. */
const SHORTEST = 12;

interface Props {
  title: string;
  description: ReactNode;
  submitLabel: string;
  /** Also asks for the password being replaced. */
  asksCurrent?: boolean;
  /** Throwing keeps the dialog open with the reason shown. */
  onSubmit: (current: string, next: string) => Promise<void>;
  onClose: () => void;
  /** Where the Back button leads, when there is a step before this one. */
  onBack?: () => void;
}

/** A new password, typed twice. */
export function PasswordDialog({ asksCurrent, onSubmit, onClose, onBack, ...words }: Props) {
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // Said once the second one is as long as the first, not while it is still being typed.
  const differs = again.length >= next.length && again !== '' && again !== next;
  const ready = [...next].length >= SHORTEST && again === next && (!asksCurrent || current !== '');
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      await onSubmit(current, next);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      {...words}
      size="md"
      submitDisabled={!ready}
      busy={busy}
      waiting={busy}
      extra={
        onBack && (
          <Button disabled={busy} onClick={onBack}>
            {t('Back')}
          </Button>
        )
      }
      onClose={onClose}
      onSubmit={() => void submit()}
    >
      <div className={styles.form} data-step="password">
        {asksCurrent && (
          <TextField
            label={t('Current password')}
            type="password"
            data-first-focus
            value={current}
            onChange={setCurrent}
          />
        )}
        <TextField
          label={t('New password')}
          type="password"
          data-first-focus={asksCurrent ? undefined : true}
          hint={t('At least {count} characters', { count: SHORTEST })}
          value={next}
          onChange={setNext}
        />
        <TextField
          label={t('New password again')}
          type="password"
          error={differs ? t("The two passwords don't match") : null}
          value={again}
          onChange={setAgain}
        />
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}

export function openChangePassword(server: { id: string; name: string }): Promise<unknown> {
  return openDialog((close) => (
    <PasswordDialog
      title={t('Change password')}
      description={t('For your account on {server}. Your other devices are signed out.', {
        server: server.name,
      })}
      submitLabel={t('Change password')}
      asksCurrent
      onClose={close}
      onSubmit={async (old, next) => {
        await call('remote.changePassword', { server: server.id, old, new: next });
        close();
        toast(t('Password changed'), { kind: 'ok' });
      }}
    />
  ));
}
