import { RotateCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { HistoryEntry } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Skeleton } from '@/ui/Skeleton';
import { momentOf, useToday } from '../parts/days';
import { openFeed, useFeeds } from './feeds';
import styles from './LastSend.module.css';
import { resend, useResending } from './resend';
import { resumeSend } from './viewing';

const useLast = (id: string): HistoryEntry | undefined =>
  useFeeds((feeds) => feeds[id]?.entries[0]);

/** This request was sent before and history is on, so there is a last send to show. `null` until read. */
export function useHasLast(id: string): boolean | null {
  const isKept = useSettings((settings) => settings.history.enabled);
  const last = useLast(id);
  const isReading = useFeeds(({ [id]: feed }) => !feed || (!feed.ready && feed.busy));
  useEffect(() => void openFeed(id, { item: id }), [id]);
  if (!isKept) return false;
  return last ? true : isReading ? null : false;
}

/**
 * Results live in memory only, so after reopening the app or the tab the last one is read back from
 * history. This shows only until it takes over the whole pane, or says why it could not be read.
 */
export function LastSend({ id }: { id: string }) {
  const last = useLast(id);
  const entry = last?.id;
  const now = useToday();
  const isResending = useResending((state) => state.now !== null);
  const [failed, setFailed] = useState<{ entry: number; why: string } | null>(null);
  useEffect(() => {
    if (entry === undefined) return;
    resumeSend(id, entry).catch((error) => setFailed({ entry, why: errorMessage(error) }));
  }, [id, entry]);
  if (!last) return null;
  if (failed?.entry !== last.id) return <Skeleton shape="lines" />;
  return (
    <div className={styles.last}>
      <div className={styles.line} data-response-row="last">
        <span>{t('Last send, {moment}', { moment: momentOf(last.at, now) })}</span>
        <Button
          size="sm"
          variant="ghost"
          className={styles.again}
          icon={RotateCw}
          disabled={isResending}
          onClick={() => void resend([last.id])}
        >
          {t('Send it again')}
        </Button>
      </div>
      <p className={styles.why}>{failed.why}</p>
    </div>
  );
}
