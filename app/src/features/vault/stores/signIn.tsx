import { Copy, ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { KeystoreSignInView, Step } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { askInTurn } from '@/features/parts/askInTurn';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { readKeystores, useKeystores } from '@/state/keystore';
import { withVault } from '@/state/vault';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import styles from './stores.module.css';

const open = new Map<string, Promise<boolean>>();

/** Signs in one connection. Needed in several places it shows one dialog. `false` when the user gives up. */
export function signIn(store: string): Promise<boolean> {
  const current = open.get(store);
  if (current) return current;
  const answer = openDialog<boolean>((close) => <SignIn store={store} close={close} />).then(
    (done) => {
      open.delete(store);
      return done ?? false;
    },
  );
  open.set(store, answer);
  return answer;
}

/** A request is waiting on a store: after signing in the engine lets it go by itself. */
export function listenForSignIns(): void {
  askInTurn('signIn', ({ run, about }, reply) => {
    if (about.type !== 'signIn') return null;
    return (
      <SignIn
        store={about.store}
        item={about.item}
        // Signed in, there is nothing left to answer.
        close={(done) => reply(done ? 'later' : 'deny')}
        later={run === null ? undefined : () => reply('later')}
      />
    );
  });
}

/** Steps typed right into this dialog, and the field names. */
const TYPED: Partial<Record<Step, () => string>> = {
  code: () => t('6-digit code of the MFA device'),
  password: () => t('Password'),
  token: () => t('New token'),
  secretId: () => t('New Secret ID'),
};

interface Props {
  store: string;
  /** The item the request is waiting for. */
  item?: string;
  close: (done: boolean) => void;
  later?: (() => void) | undefined;
}

function SignIn({ store, item, close, later }: Props) {
  const event = useKeystores(({ signIns }) => signIns[store]);
  const list = useKeystores((stores) => stores.list);
  const found = list?.find((one) => one.id === store);
  const state = found?.state.type;
  const [name, setName] = useState('');
  useEffect(() => {
    if (found) setName(found.name);
    // The store was just deleted elsewhere.
    else if (list && name) close(false);
  }, [found, list, name, close]);
  const [begun, setBegun] = useState<KeystoreSignInView | null>(null);
  const [typed, setTyped] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [round, setRound] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a larger `round` starts over
  useEffect(() => {
    let isGone = false;
    void readKeystores();
    useKeystores.setState(({ signIns }) => {
      const { [store]: _, ...rest } = signIns;
      return { signIns: rest };
    });
    setProblem(null);
    setBegun(null);
    void withVault(() => call('keystore.signIn', { id: store })).then(
      (view) => {
        if (isGone) return;
        if (!view) return close(false);
        setBegun(view);
        if (view.url) void platform.openExternal(view.url);
      },
      (error) => !isGone && setProblem(errorMessage(error)),
    );
    return () => {
      isGone = true;
    };
  }, [store, round]);

  const outcome = begun && event?.step === begun.step ? event : null;
  useEffect(() => {
    if (outcome?.state === 'done') close(true);
    if (outcome?.state === 'failed') setProblem(outcome.error);
  }, [outcome, close]);

  // The engine may have restarted, or another window cancelled: the sign-in stops without reporting done or
  // failed.
  const wasRunning = useRef(false);
  useEffect(() => {
    if (!begun?.url || outcome?.state === 'done' || outcome?.state === 'failed') {
      wasRunning.current = false;
    } else if (state === 'signingIn') {
      wasRunning.current = true;
    } else if (wasRunning.current) {
      wasRunning.current = false;
      if (state === 'ready') close(true);
      else setProblem(t('This sign-in was stopped. Select Try again to start over.'));
    }
  }, [begun, outcome, state, close]);

  const step = begun?.step;
  const ask = step && TYPED[step];
  const isTyped = ask !== undefined;
  const cancel = () => {
    void call('keystore.cancel', { id: store }).catch(() => {});
    close(false);
  };
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      await call('keystore.answer', { id: store, value: typed });
      close(true);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  const url = begun?.url;
  return (
    <Dialog
      title={t('Sign in to “{name}”', { name })}
      description={
        item === undefined
          ? undefined
          : t('The request is waiting for “{name}”. It continues by itself once you sign in.', {
              name: item,
            })
      }
      onClose={cancel}
      onDismiss={later ?? cancel}
      onSubmit={isTyped ? () => void submit() : undefined}
      submitLabel={t('Sign in')}
      submitDisabled={!typed.trim()}
      busy={busy}
      steady
      extra={
        <>
          {later && (
            <Button variant="ghost" onClick={later}>
              {t('Later')}
            </Button>
          )}
          {!isTyped && <Button onClick={cancel}>{t('Cancel')}</Button>}
        </>
      }
    >
      {problem && (
        <Banner
          kind="error"
          actions={
            !isTyped && (
              <Button size="sm" onClick={() => setRound(round + 1)}>
                {t('Try again')}
              </Button>
            )
          }
        >
          {problem}
        </Banner>
      )}
      {!begun && !problem && <p className={styles.words}>{t('Asking the store…')}</p>}
      {(step === 'browser' || step === 'device') && url && !problem && (
        <>
          <p className={styles.words}>
            {step === 'device'
              ? t(
                  'The AWS page is open in your browser. Check that its code matches the one below, then confirm.',
                )
              : t("The sign-in page is open in your browser. Come back here when you're done.")}
          </p>
          {begun?.code && <div className={styles.code}>{begun.code}</div>}
          <div className={styles.row}>
            <Button icon={ExternalLink} onClick={() => void platform.openExternal(url)}>
              {t('Open the page again')}
            </Button>
            <Button icon={Copy} onClick={() => void copyText(url)}>
              {t('Copy URL')}
            </Button>
          </div>
        </>
      )}
      {ask && (
        <TextField
          key={step}
          label={ask()}
          type={step === 'code' ? 'text' : 'password'}
          inputMode={step === 'code' ? 'numeric' : undefined}
          mono
          autoFocus
          value={typed}
          onChange={setTyped}
        />
      )}
    </Dialog>
  );
}
