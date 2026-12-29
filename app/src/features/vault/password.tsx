import { useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { showCode } from './RecoveryCode';

const SHORTEST = 8;

const hasPassword = () => useVault.getState().state?.password ?? false;

/**
 * Sets the password the first time, or changes it. `code` is the recovery code just used to open the vault.
 */
export async function changePassword(code?: string): Promise<void> {
  const isFirst = !hasPassword();
  const made = await openDialog<string>((close) => (
    <PasswordDialog isFirst={isFirst} code={code} close={close} />
  ));
  if (made) await giveCode(made);
}

/** If the code is closed by accident say so at once, not when the password is forgotten. */
async function giveCode(code: string): Promise<void> {
  if (await showCode(code)) return;
  toast(t("You haven't stored the recovery code"), {
    kind: 'warn',
    description: t(
      'If you forget the password without the code, every value in the vault is lost.',
    ),
    action: { label: t('Create a new recovery code…'), run: () => void renewCode() },
    timeout: 20_000,
  });
}

interface Props {
  isFirst: boolean;
  code: string | undefined;
  close: (code?: string) => void;
}

function PasswordDialog({ isFirst, code, close }: Props) {
  const [current, setCurrent] = useState('');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const asksCurrent = !isFirst && code === undefined;
  const isShort = password.length > 0 && [...password].length < SHORTEST;
  const isDifferent = again.length > 0 && again !== password;
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const now = isFirst ? {} : { current: code ?? current };
      close((await call('vault.setPassword', { password, ...now })).code);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={isFirst ? t('Set a vault password') : t('Change the vault password')}
      description={
        isFirst
          ? t(
              "You'll type it once each time you open the app. The vault locks again after a while without use or when the computer sleeps.",
            )
          : t("The old recovery code will stop working. You'll get a new one next.")
      }
      submitLabel={isFirst ? t('Set password') : t('Change password')}
      submitDisabled={
        !password || isShort || again !== password || (asksCurrent && !current.trim())
      }
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {asksCurrent && (
        <TextField
          label={t('Current password or recovery code')}
          type="password"
          value={current}
          onChange={setCurrent}
        />
      )}
      <TextField
        label={t('New password')}
        type="password"
        value={password}
        onChange={setPassword}
        error={isShort ? t('Needs at least {count} characters', { count: SHORTEST }) : null}
        autoComplete="new-password"
      />
      <TextField
        label={t('Type the new password again')}
        type="password"
        value={again}
        onChange={setAgain}
        error={isDifferent ? t("The two don't match") : null}
        autoComplete="new-password"
      />
    </Dialog>
  );
}

export async function removePassword(): Promise<void> {
  const done = await openDialog<true>((close) => (
    <ConfirmPassword
      title={t('Remove the vault password?')}
      description={t('Anyone who can open the app on this machine will be able to use the vault.')}
      submitLabel={t('Remove password')}
      danger
      run={async (current) => {
        await call('vault.clearPassword', { current });
        close(true);
      }}
      onClose={() => close()}
    />
  ));
  if (done) toast(t('Vault password removed'), { kind: 'ok' });
}

export async function renewCode(): Promise<void> {
  const code = await openDialog<string>((close) => (
    <ConfirmPassword
      title={t('Create a new recovery code')}
      description={t('The old code stops working right away.')}
      submitLabel={t('Create code')}
      run={async (current) => close((await call('vault.newCode', { current })).code)}
      onClose={() => close()}
    />
  ));
  if (code) await giveCode(code);
}

interface ConfirmProps {
  title: string;
  description: string;
  submitLabel: string;
  danger?: boolean;
  run: (current: string) => Promise<void>;
  onClose: () => void;
}

/** An already open vault does not mean the person at the machine owns it. */
function ConfirmPassword({ run, ...dialog }: ConfirmProps) {
  const [current, setCurrent] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    try {
      await run(current);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog {...dialog} submitDisabled={!current.trim()} busy={busy} onSubmit={() => void submit()}>
      <TextField
        label={t('Current password or recovery code')}
        type="password"
        value={current}
        onChange={(text) => {
          setCurrent(text);
          setProblem(null);
        }}
        error={problem}
      />
    </Dialog>
  );
}
