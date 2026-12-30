import { type ReactNode, useRef, useState } from 'react';
import { LINK_SCHEME } from '@/brand/name';
import type { MovedServer, Peeked, ServerView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { PasswordDialog } from '@/features/parts/PasswordDialog';
import { remoteDetail } from '@/features/parts/remoteError';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { openSyncView } from './actions';
import { BrowserSignIn } from './BrowserSignIn';
import { ForgotPassword } from './ForgotPassword';
import styles from './sync.module.css';
import { WorkspaceStep } from './WorkspaceStep';

/** Signs in again to a known server, without an invite link. */
export interface Known {
  server: string;
  address: string;
  pin: string | null;
  login: string;
}

/**
 * The server connection box: address, sign in, then choose a workspace. `invite` is the link the user just
 * pasted.
 */
export function openConnect(invite = ''): Promise<unknown> {
  return openDialog((close) => <Connect invite={invite} close={close} />);
}

export async function openSignIn(known: Known): Promise<unknown> {
  // Without a pinned certificate the server may offer its own page. Not reaching it now is left for
  // signing in to report.
  const browser = !known.pin
    ? await call('remote.peek', { text: known.address }).then(
        (found) => found.browser,
        () => false,
      )
    : false;
  return openDialog((close) => <Connect invite="" known={{ ...known, browser }} close={close} />);
}

type Found = Pick<Peeked, 'server' | 'address' | 'pin'> & { browser?: boolean };
type Login = { at: 'login'; server: Found; known: string | null; moved: MovedServer | null };
type Step =
  | { at: 'server' }
  | Login
  /** Signing in with a one-time code: the person chooses their password first. */
  | { at: 'choose'; login: Login; code: string }
  | { at: 'workspace'; server: ServerView; joining: boolean };

/** The shape of a one-time code, which nobody would pick as a password. */
const ONE_TIME_CODE = /^s1p_[A-Za-z0-9_-]{43}$/;

/** The fingerprint split into pairs, for comparing by eye. */
const grouped = (pin: string) => pin.match(/.{1,4}/g)?.join(' ') ?? pin;

interface Props {
  invite: string;
  known?: Known & { browser?: boolean };
  close: () => void;
}

function Connect({ invite, known, close }: Props) {
  const [step, setStep] = useState<Step>(
    known ? { at: 'login', server: known, known: null, moved: null } : { at: 'server' },
  );
  const [text, setText] = useState(invite);
  const [peeked, setPeeked] = useState<Peeked | null>(null);
  const [isSame, setSame] = useState(false);
  const [login, setLogin] = useState(known?.login ?? '');
  const [password, setPassword] = useState('');
  const [stay, setStay] = useState(true);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const secret = useRef<HTMLInputElement>(null);
  // Set once the server says the account signs in with a second factor.
  const [asksCode, setAsksCode] = useState(false);
  const [twoFactor, setTwoFactor] = useState('');
  const [typesHere, setTypesHere] = useState(false);

  // Whatever step fails, it stays there with the typed text intact.
  const attempt = async (work: () => Promise<void>) => {
    setBusy(true);
    setFailure(null);
    try {
      await work();
    } catch (error) {
      const detail = remoteDetail(error);
      if (detail?.need === 'code') {
        setAsksCode(true);
        setTwoFactor('');
        setFailure(detail.wrong ? t('That code is wrong or already used.') : null);
      } else {
        setFailure(errorMessage(error));
        // A failed sign-in is usually a mistyped password: select it so retyping is all it takes.
        secret.current?.select();
        secret.current?.focus();
      }
    } finally {
      setBusy(false);
    }
  };
  const toLogin = (found: Peeked) =>
    setStep({ at: 'login', server: found, known: found.known, moved: found.moved });
  const look = () =>
    attempt(async () => {
      if (peeked) return toLogin(peeked);
      const found = await call('remote.peek', { text });
      if (found.unconfirmed) setPeeked(found);
      else toLogin(found);
    });
  const signedIn = (server: ServerView, joining: boolean) => {
    setPassword('');
    if (known) close();
    else setStep({ at: 'workspace', server, joining });
  };
  const enter = async ({ server: found }: Login, secretText: string, joining: boolean) => {
    const server = await call('remote.signIn', {
      server: found.server,
      address: found.address,
      pin: found.pin,
      login,
      password: secretText,
      stay,
      code: twoFactor.trim() || undefined,
    });
    signedIn(server, joining);
  };
  const signIn = () => {
    if (step.at !== 'login') return;
    const code = password.trim();
    if (ONE_TIME_CODE.test(code)) {
      setFailure(null);
      setStep({ at: 'choose', login: step, code });
    } else void attempt(() => enter(step, password, false));
  };
  const choose = async (from: Login, code: string, chosen: string) => {
    const { server, address, pin } = from.server;
    await call('remote.choosePassword', {
      server,
      address,
      pin,
      login,
      code,
      password: chosen,
    });
    // The code is spent now. If signing in fails, the chosen password is what works.
    setPassword(chosen);
    setStep(from);
    await attempt(() => enter(from, chosen, true));
  };

  const banner = failure && <Banner kind="error">{failure}</Banner>;
  if (step.at === 'workspace') {
    const done = () => {
      close();
      openSyncView();
    };
    return <WorkspaceStep server={step.server} joining={step.joining} done={done} close={close} />;
  }
  if (step.at === 'choose') {
    const { login: from, code } = step;
    return (
      <PasswordDialog
        title={t('Choose your password')}
        description={t(
          'The one-time code works once. From now on you sign in as {name} with this password.',
          { name: login.trim() },
        )}
        submitLabel={t('Sign in')}
        onBack={() => setStep(from)}
        onClose={close}
        onSubmit={(_, chosen) => choose(from, code, chosen)}
      />
    );
  }
  const frame = (props: {
    title: string;
    description: ReactNode;
    submitLabel: string;
    disabled: boolean;
    onSubmit: () => void;
    extra?: ReactNode;
    children: ReactNode;
  }) => (
    <Dialog
      title={props.title}
      description={props.description}
      size="md"
      submitLabel={props.submitLabel}
      submitDisabled={props.disabled}
      busy={busy}
      waiting={busy}
      extra={props.extra}
      onClose={close}
      onSubmit={props.onSubmit}
    >
      <div className={styles.form} data-step={step.at}>
        {props.children}
        {banner}
      </div>
    </Dialog>
  );
  if (step.at === 'server') {
    return frame({
      title: t('Sync with a server'),
      description: t('Paste the invite link from the server owner, or type the server URL.'),
      submitLabel: t('Next'),
      disabled: !text.trim() || (peeked !== null && !isSame),
      onSubmit: look,
      children: (
        <>
          <TextField
            label={t('Invite link or server URL')}
            mono
            data-first-focus
            placeholder={`${LINK_SCHEME}://server?at=…`}
            value={text}
            onChange={(next) => {
              setText(next);
              setPeeked(null);
              setSame(false);
            }}
          />
          {peeked?.pin && (
            <>
              <Banner kind="warn">
                {t(
                  'This server uses a self-signed certificate. Before you continue, check that the fingerprint below matches the one the server printed during setup.',
                )}
              </Banner>
              <code className={styles.fingerprint}>{grouped(peeked.pin)}</code>
              <Checkbox label={t('The fingerprints match')} checked={isSame} onChange={setSame} />
            </>
          )}
        </>
      ),
    });
  }
  if (step.server.browser && !typesHere) {
    return (
      <BrowserSignIn
        server={step.server.server}
        address={step.server.address}
        pin={step.server.pin}
        onDone={(server) => signedIn(server, false)}
        onType={() => setTypesHere(true)}
        onBack={known ? undefined : () => setStep({ at: 'server' })}
        onClose={close}
      />
    );
  }
  return frame({
    title: t('Sign in to the server'),
    description: step.known
      ? t('Server “{name}” is already on this machine.', { name: step.known })
      : t('Use your account on the server, or the one-time code you were sent as the password.'),
    submitLabel: t('Sign in'),
    disabled: !login.trim() || !password || (asksCode && !twoFactor.trim()),
    onSubmit: signIn,
    extra: !known && (
      <Button
        disabled={busy}
        onClick={() => {
          setFailure(null);
          setStep({ at: 'server' });
        }}
      >
        {t('Back')}
      </Button>
    ),
    children: (
      <>
        <span className={styles.address}>{step.server.address}</span>
        {step.moved && (
          <Banner kind="warn">
            {t(
              'This server identifies itself as the one you added at {from}, but its address or certificate has changed. Sign in only if the server owner told you about this change.',
              { from: step.moved.from },
            )}
            {step.moved.workspaces.length > 0 && (
              <>
                {' '}
                {t('{names} will sync with this server.', {
                  names: step.moved.workspaces.join(', '),
                })}
              </>
            )}
          </Banner>
        )}
        <TextField
          label={t('Username')}
          value={login}
          data-first-focus={login ? undefined : true}
          onChange={setLogin}
        />
        <TextField
          label={t('Password')}
          type="password"
          ref={secret}
          value={password}
          data-first-focus={login ? true : undefined}
          onChange={setPassword}
        />
        {asksCode && (
          <TextField
            label={t('Two-factor code')}
            hint={t('From your authenticator app, or a recovery code.')}
            autoFocus
            autoComplete="one-time-code"
            value={twoFactor}
            onChange={setTwoFactor}
          />
        )}
        <Checkbox label={t('Stay signed in on this machine')} checked={stay} onChange={setStay} />
        <ForgotPassword
          server={step.server.server}
          address={step.server.address}
          pin={step.server.pin}
        />
      </>
    ),
  });
}
