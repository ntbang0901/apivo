import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { ServerView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { toastError } from '@/ui/toast';
import { ForgotPassword } from './ForgotPassword';
import styles from './sync.module.css';

interface Props {
  server: string;
  address: string;
  pin: string | null;
  /** What to know about this server before signing in to it. */
  notice?: ReactNode;
  onDone: (server: ServerView) => void;
  /** Sign in inside the app after all: a one-time code, or a browser that will not open. */
  onType: () => void;
  onBack?: (() => void) | undefined;
  onClose: () => void;
}

/** Signing in on the server's own page. The app only waits for the browser to come back. */
export function BrowserSignIn(props: Props) {
  const { server, address, pin, notice, onDone, onType, onBack, onClose } = props;
  const [page, setPage] = useState<{ id: string; url: string } | null>(null);
  const [isStarting, setStarting] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // Set while the app listens for the browser, so leaving the box stops it.
  const listening = useRef<string | null>(null);
  const giveUp = () => {
    const id = listening.current;
    listening.current = null;
    if (id) void call('remote.browserCancel', { id }).catch(() => {});
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the box goes away
  useEffect(() => giveUp, []);

  const show = (url: string) =>
    platform.openExternal(url).catch((error) => toastError(t("Couldn't open the browser"), error));
  const start = async () => {
    if (page) return show(page.url);
    setStarting(true);
    setFailure(null);
    let id: string | null = null;
    try {
      const next = await call('remote.browserStart', { server, address });
      id = next.id;
      listening.current = id;
      setPage(next);
      setStarting(false);
      void show(next.url);
      const signed = await call('remote.browserWait', { id });
      if (listening.current !== id) return;
      listening.current = null;
      onDone(signed);
    } catch (error) {
      // Given up on purpose: nothing to report.
      if (id && listening.current !== id) return;
      listening.current = null;
      setPage(null);
      setStarting(false);
      setFailure(errorMessage(error));
    }
  };

  return (
    <Dialog
      title={t('Sign in to the server')}
      description={t("Sign in on the server's own page, in your browser.")}
      size="md"
      submitLabel={page ? t('Open the page again') : t('Open browser')}
      busy={isStarting}
      waiting={isStarting}
      onClose={onClose}
      onSubmit={() => void start()}
      extra={
        <>
          {onBack && <Button onClick={onBack}>{t('Back')}</Button>}
          <Button
            variant="ghost"
            onClick={() => {
              giveUp();
              onType();
            }}
          >
            {t('Type the password here')}
          </Button>
        </>
      }
    >
      <div className={styles.form} data-step="browser">
        <span className={styles.address}>{address}</span>
        {notice}
        <span>
          {t('Got a one-time code? Choose “{button}”.', { button: t('Type the password here') })}
        </span>
        <ForgotPassword server={server} address={address} pin={pin} />
        {page && (
          <Banner
            actions={
              <Button size="sm" onClick={() => void copyText(page.url)}>
                {t('Copy page address')}
              </Button>
            }
          >
            {t('Waiting for you to sign in in the browser…')}
          </Banner>
        )}
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}
