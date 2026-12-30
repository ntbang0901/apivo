import { Copy, Download } from 'lucide-react';
import { useState } from 'react';
import { APP_NAME } from '@/brand/name';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { guarded } from './confirm';
import { Qr } from './Qr';
import { remoteKind } from './remote';
import { loseIt } from './Secret';
import styles from './server.module.css';

type Setup = { secret: string; qr: string[] };

/** The codes that get in without the authenticator. Shown once, so closing takes a tick. */
function Codes({ codes, close }: { codes: string[]; close: () => void }) {
  const [saved, setSaved] = useState(false);
  const text = codes.join('\n');
  const leave = async () => {
    if (saved || (await loseIt(t('The recovery codes')))) close();
  };
  const download = async () => {
    const path = await platform.pickSavePath({
      title: t('Save the recovery codes'),
      name: `${APP_NAME}-recovery-codes.txt`,
    });
    if (!path) return;
    try {
      await call('vault.saveCode', { path, text: `${text}\n` });
      toast(t('Saved the recovery codes'), { kind: 'ok', description: path });
    } catch (error) {
      toastError(t("Couldn't save"), error);
    }
  };
  return (
    <Dialog
      title={t('Keep your recovery codes')}
      description={t(
        'Each code signs you in once when your authenticator is not at hand. They are shown only now.',
      )}
      size="md"
      steady
      cancelLabel={t('Close')}
      submitLabel={t('Done')}
      submitDisabled={!saved}
      onClose={() => void leave()}
      onSubmit={close}
    >
      <div className={styles.form}>
        <ul className={styles.codes}>
          {codes.map((code) => (
            <li key={code}>{code}</li>
          ))}
        </ul>
        <div className={styles.actions}>
          <Button size="sm" icon={Copy} onClick={() => void copyText(text)}>
            {t('Copy codes')}
          </Button>
          <Button size="sm" icon={Download} onClick={() => void download()}>
            {t('Download .txt')}
          </Button>
        </div>
        <Checkbox label={t('I saved these codes')} checked={saved} onChange={setSaved} />
      </div>
    </Dialog>
  );
}

const showCodes = (codes: string[]): Promise<unknown> =>
  openDialog((close) => <Codes codes={codes} close={close} />);

/** Scan, then type the first code: nothing changes on the server until that code passes. */
function Enable({
  server,
  setup,
  close,
}: {
  server: string;
  setup: Setup;
  close: (codes?: string[]) => void;
}) {
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      const done = await guarded(server, () =>
        call('remote.confirmTwoFactor', { server, code: code.trim() }),
      );
      if (done) close(done.value.codes);
      else setBusy(false);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Turn on two-factor sign-in')}
      description={t('Scan the picture with an authenticator app, then type the code it shows.')}
      size="md"
      steady
      submitLabel={t('Turn on')}
      submitDisabled={code.trim().length < 6}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        <Qr rows={setup.qr} />
        <div className={styles.field}>
          <span>{t("Can't scan it? Type this key into the app:")}</span>
          <code className={styles.secret}>{setup.secret}</code>
        </div>
        <TextField
          label={t('Six-digit code')}
          data-first-focus
          inputMode="numeric"
          autoComplete="one-time-code"
          value={code}
          onChange={setCode}
        />
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}

export async function turnOnTwoFactor(server: string): Promise<boolean> {
  let setup: { value: Setup } | null;
  try {
    setup = await guarded(server, () => call('remote.startTwoFactor', { server }));
  } catch (error) {
    toastError(t("Couldn't turn on two-factor sign-in"), error);
    return false;
  }
  if (!setup) return false;
  const { value } = setup;
  const codes = await openDialog<string[]>((close) => (
    <Enable server={server} setup={value} close={close} />
  ));
  if (!codes) return false;
  void showCodes(codes);
  return true;
}

/** Turning it off and making new codes both take the password and a code. */
function Proof({
  title,
  description,
  submitLabel,
  danger,
  work,
  close,
}: {
  title: string;
  description: string;
  submitLabel: string;
  danger?: boolean;
  work: (password: string, code: string) => Promise<string[]>;
  close: (codes?: string[]) => void;
}) {
  const [password, setPassword] = useState('');
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      close(await work(password, code.trim()));
    } catch (error) {
      setFailure(
        remoteKind(error) === 'confirm'
          ? t('That code is wrong or already used.')
          : errorMessage(error),
      );
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={title}
      description={description}
      size="md"
      submitLabel={submitLabel}
      danger={danger ?? false}
      submitDisabled={!password || !code.trim()}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        <TextField
          label={t('Password')}
          type="password"
          data-first-focus
          value={password}
          onChange={setPassword}
        />
        <TextField
          label={t('Two-factor code')}
          hint={t('From your authenticator app, or a recovery code.')}
          autoComplete="one-time-code"
          value={code}
          onChange={setCode}
        />
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}

export async function turnOffTwoFactor(server: string): Promise<boolean> {
  const done = await openDialog<string[]>((close) => (
    <Proof
      title={t('Turn off two-factor sign-in?')}
      description={t('Your password alone will sign in again. The recovery codes stop working.')}
      submitLabel={t('Turn off')}
      danger
      work={async (password, code) => {
        await call('remote.disableTwoFactor', { server, password, code });
        return [];
      }}
      close={close}
    />
  ));
  if (done) toast(t('Two-factor sign-in is off'), { kind: 'ok' });
  return done !== undefined;
}

export async function newRecoveryCodes(server: string): Promise<boolean> {
  const codes = await openDialog<string[]>((close) => (
    <Proof
      title={t('Make new recovery codes')}
      description={t('The codes you have now stop working.')}
      submitLabel={t('Make new codes')}
      work={async (password, code) =>
        (await call('remote.newRecoveryCodes', { server, password, code })).codes
      }
      close={close}
    />
  ));
  if (!codes) return false;
  void showCodes(codes);
  return true;
}
