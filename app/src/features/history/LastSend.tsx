import { History, RotateCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { HistoryEntry, PeekedSend } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Skeleton } from '@/ui/Skeleton';
import { momentOf, useToday } from '../parts/days';
import { httpTone, pillClass } from '../parts/responseHeader/StatusPill';
import { openFeed, useFeeds } from './feeds';
import styles from './LastSend.module.css';
import { resend, useResending } from './resend';
import { showSendOrSay } from './viewing';

const useLast = (id: string): HistoryEntry | undefined =>
  useFeeds((feeds) => feeds[id]?.entries[0]);

/** This request was sent and history is on, so there is a previous send to show. `null` until read. */
export function useHasLast(id: string): boolean | null {
  const isKept = useSettings((settings) => settings.history.enabled);
  const last = useLast(id);
  const isReading = useFeeds(({ [id]: feed }) => !feed || (!feed.ready && feed.busy));
  useEffect(() => void openFeed(id, { item: id }), [id]);
  if (!isKept) return false;
  return last ? true : isReading ? null : false;
}

/**
 * The result of the latest send, for skimming only: gray, not the response being viewed, so scripts, tests
 * and baselines ignore it.
 */
export function LastSend({ id }: { id: string }) {
  const last = useLast(id);
  const now = useToday();
  const isResending = useResending((state) => state.now !== null);
  const read = usePeek(last?.id);
  const peek = typeof read === 'string' ? null : read;
  if (!last) return null;
  const open = () => void showSendOrSay(id, last.id);
  return (
    <div className={styles.last}>
      <div className={styles.line} data-response-row="last">
        <span>{t('Last send, {moment}', { moment: momentOf(last.at, now) })}</span>
        {peek && <Facts peek={peek} />}
        <span className={styles.actions}>
          <Button size="sm" variant="ghost" icon={History} onClick={open}>
            {t('View')}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={RotateCw}
            disabled={isResending}
            onClick={() => void resend([last.id])}
          >
            {t('Send it again')}
          </Button>
        </span>
      </div>
      {typeof read === 'string' ? (
        <p className={styles.why}>{read}</p>
      ) : peek ? (
        <Preview peek={peek} onOpen={open} />
      ) : (
        <Skeleton shape="lines" />
      )}
    </div>
  );
}

/** Reads the start of a send, or why it cannot be read. Answers for another send are not shown. */
function usePeek(entry: number | undefined): PeekedSend | string | null {
  const [read, setRead] = useState<{ entry: number; peek: PeekedSend | string } | null>(null);
  useEffect(() => {
    if (entry === undefined) return;
    let stale = false;
    call('history.peek', { id: entry }).then(
      (peek) => !stale && setRead({ entry, peek }),
      (error) => !stale && setRead({ entry, peek: errorMessage(error) }),
    );
    return () => {
      stale = true;
    };
  }, [entry]);
  return read && read.entry === entry ? read.peek : null;
}

function Facts({ peek: { status, reason, elapsed, received } }: { peek: PeekedSend }) {
  if (status === null) return <span className={pillClass('error')}>{t('No response')}</span>;
  return (
    <>
      <span className={pillClass(httpTone(status))}>
        {status}
        {reason && <span> {reason}</span>}
      </span>
      <span className={styles.number}>{formatMs(elapsed)}</span>
      <span className={styles.number}>{formatBytes(received)}</span>
    </>
  );
}

function Preview({ peek, onOpen }: { peek: PeekedSend; onOpen: () => void }) {
  const { status, error, saved, text, more } = peek;
  const why =
    status === null
      ? error && sentence(error)
      : !saved
        ? t("This send's body wasn't kept, only the status and headers.")
        : text === null
          ? t("The body isn't text. Choose View to see it.")
          : text === ''
            ? t('The response has no body')
            : null;
  if (why !== null) return <p className={styles.why}>{why}</p>;
  return (
    <section
      className={styles.preview}
      aria-label={t('Body of the last send')}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: focus is needed here to scroll and to open with Enter
      tabIndex={0}
      onClick={() => {
        // Selecting text to copy does not open it.
        if (!window.getSelection()?.toString()) onOpen();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Enter') onOpen();
      }}
    >
      <pre>
        {(text ?? '').split('\n').map((line, index) => (
          <span key={index}>{line}</span>
        ))}
      </pre>
      {more && (
        <p className={styles.more}>{t('There is more. Click to open the whole response.')}</p>
      )}
    </section>
  );
}
