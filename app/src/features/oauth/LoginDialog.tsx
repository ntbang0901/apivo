import { Copy, ExternalLink, Logs, RotateCw } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import type { LoginStep, LoginView } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { showArea } from '@/shell/areas';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { TextField } from '@/ui/TextField';
import { useNow } from './Life';
import styles from './LoginDialog.module.css';
import { answerLogin, openLogin, openPage, useLogins } from './logins';

/** The dialog's outcome. `again` means the user wants to start over. */
export type Ending = LoginView | 'again';

interface Props {
  id: string;
  close: (ending?: Ending) => void;
}

/** Waits for the user to finish signing in. Closes by itself once there is a token. */
export function LoginDialog({ id, close }: Props) {
  const view = useLogins((state) => state.views[id]);
  useEffect(() => {
    if (view?.state === 'done' || view?.state === 'cancelled') close(view);
  }, [view, close]);
  if (!view) return null;
  if (view.state === 'failed') return <Broken view={view} close={close} />;
  if (view.step?.type === 'device') {
    return <Device step={view.step} view={view} onClose={() => close()} />;
  }
  if (view.step) return <Browser step={view.step} view={view} onClose={() => close()} />;
  return null;
}

function Broken({ view, close }: { view: LoginView; close: Props['close'] }) {
  const inspect = () => {
    close(view);
    showArea('drawer', 'console');
  };
  return (
    <Dialog
      title={t("Couldn't get a token")}
      onClose={() => close(view)}
      extra={
        <>
          <Button icon={RotateCw} variant="primary" onClick={() => close('again')}>
            {t('Sign in again')}
          </Button>
          <Button icon={Logs} onClick={inspect}>
            {t('Show in console')}
          </Button>
        </>
      }
    >
      <Banner kind="error">
        <span className="selectable">{sentence(view.error ?? t('Unknown reason'))}</span>
      </Banner>
    </Dialog>
  );
}

interface StepProps<T> {
  step: Extract<LoginStep, { type: T }>;
  view: LoginView;
  onClose: () => void;
}

function Browser({ step, view, onClose }: StepProps<'browser'>) {
  const [address, setAddress] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const busy = view.state === 'exchanging';
  const inWindow = !step.listens && platform.openAuthWindow !== undefined;
  const submit = async () => {
    setProblem(null);
    try {
      await answerLogin(view.id, address);
    } catch (error) {
      setProblem(sentence(errorMessage(error)));
    }
  };
  return (
    <Dialog
      title={t('Sign in to get a token')}
      size="md"
      steady
      submitLabel={t('Use this URL')}
      submitDisabled={!address.trim()}
      busy={busy}
      onClose={onClose}
      onSubmit={() => void submit()}
    >
      <p>
        {step.listens
          ? t(
              'The sign-in page is open in your browser. Finish there and the app picks up the token.',
            )
          : inWindow
            ? t(
                'Sign in using the window that just opened. The app picks up the token when you finish.',
              )
            : t(
                "The sign-in page is open in your browser. This callback URL isn't on your machine, so the app can't pick it up. Paste the URL below.",
              )}
      </p>
      <div className={styles.actions}>
        <Button
          icon={ExternalLink}
          onClick={() => openLogin(view.id, step)}
          {...(step.listens || inWindow ? { 'data-first-focus': true } : {})}
        >
          {t('Open the sign-in page again')}
        </Button>
        <Button icon={Copy} onClick={() => void copyText(step.url, t('URL copied'))}>
          {t('Copy URL')}
        </Button>
      </div>
      <Status view={view} />
      {view.notice && sentence(view.notice) !== problem && (
        <Banner kind="warn">{sentence(view.notice)}</Banner>
      )}
      <TextField
        label={t('Paste the URL after signing in')}
        hint={t(
          'Use this when the browser stops at an empty or error page after you sign in. Copy everything in its address bar.',
        )}
        mono
        value={address}
        onChange={(text) => {
          setAddress(text);
          setProblem(null);
        }}
        error={problem}
        placeholder={`${step.callback}?code=…`}
      />
    </Dialog>
  );
}

function Device({ step, view, onClose }: StepProps<'device'>) {
  return (
    <Dialog title={t('Enter the code to sign in')} size="md" steady onClose={onClose}>
      <p>
        {t('Open this page on any device, then enter the code below.')}{' '}
        <span className="selectable mono">{step.page}</span>
      </p>
      <output className={styles.code} aria-label={t('Device code')}>
        {step.code}
      </output>
      <div className={styles.actions}>
        <Button
          variant="primary"
          icon={ExternalLink}
          data-first-focus
          onClick={() => openPage(step.filledPage ?? step.page)}
        >
          {t('Open the sign-in page')}
        </Button>
        <Button icon={Copy} onClick={() => void copyText(step.code, t('Code copied'))}>
          {t('Copy code')}
        </Button>
      </div>
      <Status view={view}>
        <Button onClick={onClose}>{t('Cancel')}</Button>
      </Status>
    </Dialog>
  );
}

/** What is being waited for, and until when. */
function Status({ view: { state, until }, children }: { view: LoginView; children?: ReactNode }) {
  const left = Math.max(0, Math.ceil(((until ?? 0) - useNow()) / 1000));
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
  return (
    <div className={styles.status}>
      <Spinner size={14} />
      <span role="status">
        {state === 'exchanging'
          ? t('Signed in, getting the token')
          : t('Waiting for you to sign in')}
      </span>
      {state === 'waiting' && until !== null && (
        <span className={styles.clock}>{t('{time} left', { time: clock })}</span>
      )}
      {children && <div className={styles.end}>{children}</div>}
    </div>
  );
}
