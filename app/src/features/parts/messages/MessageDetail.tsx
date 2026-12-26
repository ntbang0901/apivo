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
  /** Tin đã bị bỏ khỏi kho. */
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
  // Đang đọc tin kế tiếp thì giữ nội dung cũ, để khung và kiểu xem không bị dựng lại.
  const content = isOwn || !(problem || isGone) ? read : null;
  const save = async () => {
    try {
      const name = `tin-${row.seq}.${ENDINGS[row.kind] ?? 'bin'}`;
      const path = await platform.pickSavePath({ title: t('Lưu tin'), name });
      if (!path) return;
      await call('live.save', { log, seq: row.seq, path });
      toast(t('Đã lưu tin'), { kind: 'ok', description: path });
    } catch (error) {
      toastError(t('Chưa lưu được tin'), error);
    }
  };
  const full = formatDate(row.at, { day: 'numeric', month: 'numeric', year: 'numeric' });
  return (
    <section
      className={styles.detail}
      aria-label={t('Chi tiết tin')}
      onKeyDown={(event) => {
        // Ô tìm trong nội dung tự đóng bằng Esc trước.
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
            <span>{t('Sau tin trước {time} giây', { time: seconds(read.sincePrevious) })}</span>
          )}
        </div>
        <IconButton label={t('Đóng chi tiết')} icon={X} size="sm" onClick={onClose} />
      </header>
      <p className={styles.hint}>
        {t('Shift+bấm một tin khác, hoặc Shift+mũi tên, để xem hai tin cách nhau bao lâu.')}
      </p>
      {isGone && <Banner kind="warn">{t('Tin này đã bị bỏ để nhường chỗ')}</Banner>}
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
