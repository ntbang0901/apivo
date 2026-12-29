import { type ReactNode, useRef, useState } from 'react';
import { LINK_SCHEME } from '@/brand/name';
import type { MovedServer, Peeked, ServerView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { openSyncView } from './actions';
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

export function openSignIn(known: Known): Promise<unknown> {
  return openDialog((close) => <Connect invite="" known={known} close={close} />);
}

type Step =
  | { at: 'server' }
  | {
      at: 'login';
      server: Pick<Peeked, 'server' | 'address' | 'pin'>;
      known: string | null;
      moved: MovedServer | null;
    }
  | { at: 'workspace'; server: ServerView };

/** The fingerprint split into pairs, for comparing by eye. */
const grouped = (pin: string) => pin.match(/.{1,4}/g)?.join(' ') ?? pin;

interface Props {
  invite: string;
  known?: Known;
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

  // Whatever step fails, it stays there with the typed text intact.
  const attempt = async (work: () => Promise<void>) => {
    setBusy(true);
    setFailure(null);
    try {
      await work();
    } catch (error) {
      setFailure(errorMessage(error));
      // A failed sign-in is usually a mistyped password: select it so retyping is all it takes.
      secret.current?.select();
      secret.current?.focus();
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
  const signIn = () =>
    attempt(async () => {
      if (step.at !== 'login') return;
      const { server: id, address, pin } = step.server;
      const server = await call('remote.signIn', {
        server: id,
        address,
        pin,
        login,
        password,
        stay,
      });
      setPassword('');
      if (known) close();
      else setStep({ at: 'workspace', server });
    });

  const banner = failure && <Banner kind="error">{failure}</Banner>;
  if (step.at === 'workspace') {
    const done = () => {
      close();
      openSyncView();
    };
    return <WorkspaceStep server={step.server} done={done} close={close} />;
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
  return frame({
    title: t('Sign in to the server'),
    description: step.known
      ? t('Server “{name}” is already on this machine.', { name: step.known })
      : t('Use the account the server owner created for you.'),
    submitLabel: t('Sign in'),
    disabled: !login.trim() || !password,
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
        <Checkbox label={t('Stay signed in on this machine')} checked={stay} onChange={setStay} />
      </>
    ),
  });
}
