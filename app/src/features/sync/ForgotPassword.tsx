import { useEffect, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { PasswordDialog } from '@/features/parts/PasswordDialog';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './sync.module.css';

interface Place {
  server: string;
  address: string;
  pin: string | null;
}

/** "Forgot password?" on the way to signing in, only where the server can mail a link. */
export function ForgotPassword({ server, address, pin }: Place) {
  const [sendsMail, setSendsMail] = useState(false);
  useEffect(() => {
    let gone = false;
    // Not reaching the server now is left for signing in to report.
    call('remote.sendsMail', { server, address, pin }).then(
      (sends) => {
        if (!gone) setSendsMail(sends);
      },
      () => {},
    );
    return () => {
      gone = true;
    };
  }, [server, address, pin]);
  if (!sendsMail) return null;
  const place = { server, address, pin };
  return (
    <Button
      variant="ghost"
      size="sm"
      className={styles.forgot}
      onClick={() => void openForgot(place)}
    >
      {t('Forgot password?')}
    </Button>
  );
}

/** Goes straight to choosing the password when the link is already at hand. */
export const openForgot = (place: Place, link = ''): Promise<unknown> =>
  openDialog((close) => <Forgot place={place} link={link} close={close} />);

type Stage = 'ask' | 'sent' | 'link' | 'password';

function Forgot({ place, link: given, close }: { place: Place; link: string; close: () => void }) {
  const [stage, setStage] = useState<Stage>(given ? 'password' : 'ask');
  const [email, setEmail] = useState('');
  const [link, setLink] = useState(given);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const go = (next: Stage) => {
    setFailure(null);
    setStage(next);
  };
  const send = async () => {
    setBusy(true);
    setFailure(null);
    try {
      await call('remote.forgotPassword', { ...place, email });
      go('sent');
    } catch (error) {
      setFailure(errorMessage(error));
    }
    setBusy(false);
  };
  if (stage === 'password') {
    return (
      <PasswordDialog
        title={t('Choose a new password')}
        description={t('You are signed out everywhere. API keys keep working.')}
        submitLabel={t('Change password')}
        onBack={() => go('link')}
        onClose={close}
        onSubmit={async (_, password) => {
          await call('remote.resetPassword', { ...place, link, password });
          close();
          toast(t('Your password is changed. Sign in with it.'), { kind: 'ok' });
        }}
      />
    );
  }
  if (stage === 'link') {
    return (
      <Dialog
        title={t('I have a reset link')}
        description={t('Paste the whole link from the mail.')}
        size="md"
        submitLabel={t('Next')}
        submitDisabled={!link.trim()}
        onClose={close}
        onSubmit={() => go('password')}
        extra={<Button onClick={() => go('ask')}>{t('Back')}</Button>}
      >
        <TextField label={t('Reset link')} mono data-first-focus value={link} onChange={setLink} />
      </Dialog>
    );
  }
  if (stage === 'sent') {
    return (
      <Dialog
        title={t('Check your mail')}
        description={t(
          'If an account here uses {email}, a link is on its way. It works once, for one hour.',
          { email: email.trim() },
        )}
        size="md"
        cancelLabel={t('Done')}
        submitLabel={t('I have a reset link')}
        onClose={close}
        onSubmit={() => go('link')}
      />
    );
  }
  return (
    <Dialog
      title={t('Reset your password')}
      description={t('The server mails a link to the address saved on your account.')}
      size="md"
      submitLabel={t('Send link')}
      submitDisabled={!email.trim()}
      busy={busy}
      waiting={busy}
      onClose={close}
      onSubmit={() => void send()}
      extra={<Button onClick={() => go('link')}>{t('I have a reset link')}</Button>}
    >
      <div className={styles.form}>
        <TextField
          label={t('Email')}
          type="email"
          data-first-focus
          value={email}
          onChange={setEmail}
        />
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}
