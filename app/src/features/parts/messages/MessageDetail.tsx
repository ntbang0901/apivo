import { X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { MessageRow, MessageText, PayloadKind } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatDate, formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { secondOf } from '../days';
import { PayloadView } from '../payload/PayloadView';
import { sideName } from './MessageRow';
import styles from './Messages.module.css';

const FIRST = 1024 * 1024;
const MOST = 16 * FIRST;
const ENDINGS: Partial<Record<PayloadKind, string>> = {
  text: 'txt',
  json: 'json',
  xml: 'xml',
  html: 'html',
};

export const seconds = (ms: number): string => formatNumber(ms / 1000, 3);

interface Props {
  log: string;
  row: MessageRow;
  /** The message was dropped from the store. */
  isGone: boolean;
  onClose: () => void;
}

export function MessageDetail({ log, row, isGone, onClose }: Props) {
  const [asked, setAsked] = useState({ seq: row.seq, limit: FIRST });
  const limit = asked.seq === row.seq ? asked.limit : FIRST;
  const [read, setRead] = useState<(MessageText & { seq: number }) | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    let stale = false;
    setProblem(null);
    call('live.message', { log, seq: row.seq, limit }).then(
      (text) => !stale && setRead({ ...text, seq: row.seq }),
      (error) => !stale && setProblem(errorMessage(error)),
    );
    return () => {
      stale = true;
    };
  }, [log, row.seq, limit]);
  const isOwn = read?.seq === row.seq;
  // While the next message is read keep the old content, so the pane and view mode are not rebuilt.
  const content = isOwn || !(problem || isGone) ? read : null;
  const save = async () => {
    try {
      const name = `tin-${row.seq}.${ENDINGS[row.kind] ?? 'bin'}`;
      const path = await platform.pickSavePath({ title: t('Save message'), name });
      if (!path) return;
      await call('live.save', { log, seq: row.seq, path });
      toast(t('Message saved'), { kind: 'ok', description: path });
    } catch (error) {
      toastError(t("Couldn't save the message"), error);
    }
  };
  const full = formatDate(row.at, { day: 'numeric', month: 'numeric', year: 'numeric' });
  return (
    <section
      className={styles.detail}
      aria-label={t('Message details')}
      onKeyDown={(event) => {
        // The content search box closes by its own Esc first.
        if (event.key !== 'Escape' || event.defaultPrevented || event.nativeEvent.isComposing)
          return;
        event.stopPropagation();
        onClose();
      }}
    >
      <header className={styles.about}>
        <div className={styles.facts}>
          <b>{sideName(row.side)}</b>
          <span>{`${secondOf(row.at, true)} ${full}`}</span>
          <span>{formatBytes(row.size)}</span>
          {isOwn && read.sincePrevious !== null && (
            <span>
              {t('{time} s after the previous message', { time: seconds(read.sincePrevious) })}
            </span>
          )}
        </div>
        <IconButton label={t('Close details')} icon={X} size="sm" onClick={onClose} />
      </header>
      <p className={styles.hint}>
        {t(
          'Shift+click another message, or use Shift+arrows, to see the time between two messages.',
        )}
      </p>
      {isGone && <Banner kind="warn">{t('This message was dropped to make room')}</Banner>}
      {problem && !isGone && <Banner kind="error">{problem}</Banner>}
      {content && (
        <PayloadView
          kind={content.kind}
          text={content.text}
          size={content.size}
          cut={content.cut}
          {...(limit < MOST && {
            onMore: () => setAsked({ seq: row.seq, limit: Math.min(MOST, limit * 4) }),
          })}
          {...(!isGone && { onSave: () => void save() })}
        />
      )}
    </section>
  );
}
