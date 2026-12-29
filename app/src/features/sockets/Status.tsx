import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { formatNumber, fromEngine, sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { pillClass } from '../parts/responseHeader/StatusPill';
import { meaningOf } from './codes';
import { disconnect, retry } from './live';
import { showSetting } from './SettingsSection';
import styles from './Status.module.css';
import type { Live } from './store';

/** Where the connection stands, and what can be done with it at once. */
export function Status({ id, live }: { id: string; live: Live }) {
  const { view } = live;
  const store = live.stores?.[0];
  return (
    <div className={styles.status} data-state={view.state} role="status">
      {/* Once connected the green pill already says so. */}
      {view.state !== 'open' && (
        <span className={clsx(styles.dot, styles[view.state])} aria-hidden />
      )}
      {view.state === 'connecting' && !store && <span>{t('Connecting…')}</span>}
      {store && (
        <span className={styles.busy} title={store}>
          {t('Reading a value from “{store}”…', { store })}
        </span>
      )}
      {view.state === 'open' && <Connected live={live} />}
      {view.state === 'waiting' && <Waiting id={id} live={live} />}
      {view.state === 'closed' && <Closed id={id} live={live} />}
    </div>
  );
}

/** The current time, changing every second. */
function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** `4:05`, or `1:02:03` past an hour. */
function duration(ms: number): string {
  const all = Math.max(0, Math.floor(ms / 1000));
  const two = (value: number) => String(value).padStart(2, '0');
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  return hours ? `${hours}:${two(minutes)}:${two(seconds)}` : `${minutes}:${two(seconds)}`;
}

function Connected({ live: { view, isClosing } }: { live: Live }) {
  const now = useNow();
  return (
    <>
      <b className={pillClass(isClosing ? 'plain' : 'ok')}>
        {isClosing ? t('Disconnecting…') : t('Connected')}
      </b>
      {/* A clock ticking every second is not read out to screen reader users. */}
      <span className={styles.quiet} aria-hidden>
        {duration(now - (view.since ?? now))}
      </span>
      {view.protocol && <span className={styles.quiet}>Subprotocol: {view.protocol}</span>}
      {view.url && (
        <span className={clsx(styles.url, 'selectable')} title={view.url}>
          {view.url}
        </span>
      )}
    </>
  );
}

function Waiting({ id, live: { view } }: { id: string; live: Live }) {
  const now = useNow();
  const { retry: next } = view;
  if (!next) return null;
  const seconds = formatNumber(Math.max(0, Math.ceil((next.at - now) / 1000)));
  return (
    <>
      {/* Like the clock above: read once per attempt. */}
      <span aria-hidden>
        {t('Reconnecting in {seconds} s, attempt {attempt} of {of}', {
          seconds,
          attempt: next.attempt,
          of: next.of,
        })}
      </span>
      <span className="sr-only">
        {t('Waiting to reconnect, attempt {attempt} of {of}', {
          attempt: next.attempt,
          of: next.of,
        })}
      </span>
      <Button size="sm" onClick={() => void retry(id)}>
        {t('Connect now')}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => void disconnect(id)}>
        {t('Stop')}
      </Button>
    </>
  );
}

function Closed({ id, live: { view } }: { id: string; live: Live }) {
  const { closed, report } = view;
  if (!closed) {
    if (report?.state === 'cancelled') return <span>{t('Stopped connecting')}</span>;
    const status = report?.response?.status;
    return (
      <span>
        {status
          ? t("Couldn't connect, the server replied {status}", { status })
          : t("Couldn't connect")}
      </span>
    );
  }
  const { by, code, reason } = closed;
  const said = () => {
    if (by === 'app') return t('Disconnected');
    if (by === 'lost') return t('Connection lost, {reason}', { reason: fromEngine(reason) });
    if (by === 'fault') return t('Disconnected: {reason}', { reason: fromEngine(reason) });
    if (by === 'tooBig') return reason;
    if (code === null) return t('The server closed the connection');
    return reason
      ? t('The server closed the connection: {code}, {reason}', { code, reason })
      : t('The server closed the connection: {code}', { code });
  };
  const meaning = by === 'server' && code !== null ? meaningOf(code) : null;
  return (
    <>
      <span className="selectable">{sentence(said())}</span>
      {meaning && <span className={styles.quiet}>{meaning}</span>}
      {by === 'tooBig' && (
        <Button size="sm" onClick={() => showSetting(id, 'maxMessageMb')}>
          {t('Raise the largest message size')}
        </Button>
      )}
    </>
  );
}
