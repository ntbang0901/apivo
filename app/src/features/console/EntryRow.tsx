import clsx from 'clsx';
import {
  ChevronRight,
  CircleAlert,
  Database,
  FlaskConical,
  Info,
  type LucideIcon,
  TriangleAlert,
  Vault,
} from 'lucide-react';
import type { MouseEvent } from 'react';
import type { ConsoleBody } from '@/engine/api';
import { HopDetails, HopRow } from '@/features/parts/HopDetails';
import { formatDate, formatNumber, sentence, t } from '@/i18n';
import styles from './EntryRow.module.css';
import type { Line } from './entries';
import { Message } from './Message';

interface Props {
  line: Line;
  /** Hiện giờ ở đầu dòng. */
  timed: boolean;
  open: boolean;
  onToggle: () => void;
  /** Mở request đã sinh ra dòng này. Thiếu khi nó không còn. */
  onOpenSource?: (() => void) | undefined;
}

export const TIME = { hour: '2-digit', minute: '2-digit', second: '2-digit' } as const;

export function EntryRow({ line, timed, open, onToggle, onOpenSource }: Props) {
  const { entry, count, lastAt } = line;
  const { body, at, name } = entry;
  const hasMore = body.type === 'traffic' || (body.type === 'scriptError' && body.problem.stack);
  const { icon: Icon, tone, label } = lookOf(body);
  const toggleByText = ({ target }: MouseEvent) => {
    // Bôi đen chữ để chép cũng kết thúc bằng một lần bấm.
    const isSelecting = window.getSelection()?.isCollapsed === false;
    if (hasMore && !isSelecting && !(target as Element).closest('button')) onToggle();
  };
  return (
    <div className={clsx(styles.entry, tone && styles[tone])}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: bàn phím dùng nút Chi tiết ở đầu dòng */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: như trên */}
      <div className={styles.line} onClick={toggleByText}>
        {timed && (
          <time className={styles.time} dateTime={new Date(at).toISOString()}>
            {formatDate(at, TIME)}
          </time>
        )}
        {hasMore ? (
          <button
            type="button"
            aria-expanded={open}
            aria-label={t('Chi tiết')}
            className={styles.toggle}
            onClick={onToggle}
          >
            <ChevronRight size={13} aria-hidden className={clsx(open && styles.open)} />
          </button>
        ) : (
          <span className={styles.icon}>
            {Icon && <Icon size={13} role="img" aria-label={label} />}
          </span>
        )}
        <div className={clsx(styles.message, 'selectable')}>
          <Message body={body} />
        </div>
        {count > 1 && (
          <span
            className={styles.count}
            title={t('Lặp lại {count} lần, lần cuối lúc {time}', {
              count: formatNumber(count),
              time: formatDate(lastAt, TIME),
            })}
          >
            {t('{count} lần', { count: formatNumber(count) })}
          </span>
        )}
        {name && (
          <button
            type="button"
            className={styles.source}
            disabled={!onOpenSource}
            onClick={onOpenSource}
          >
            {name}
          </button>
        )}
      </div>
      {open && hasMore && (
        <div className={styles.details}>
          <Details body={body} />
        </div>
      )}
    </div>
  );
}

function Details({ body }: { body: ConsoleBody }) {
  if (body.type === 'scriptError') {
    return <pre className={clsx(styles.stack, 'selectable')}>{body.problem.stack}</pre>;
  }
  if (body.type !== 'traffic') return null;
  const { hops, error } = body;
  const [only] = hops;
  return (
    <>
      {error && (
        <p className="selectable">
          {sentence([error.message, error.hint].filter(Boolean).join('. '))}
        </p>
      )}
      {only && hops.length === 1 ? (
        <HopDetails hop={only} withReceivedBody />
      ) : (
        hops.map((hop, index) => <HopRow key={index} hop={hop} open={false} withReceivedBody />)
      )}
    </>
  );
}

interface Look {
  icon?: LucideIcon;
  tone?: 'error' | 'warn' | 'info' | 'debug';
  label?: string;
}

function lookOf(body: ConsoleBody): Look {
  switch (body.type) {
    case 'log':
      return {
        log: {},
        debug: { tone: 'debug' as const },
        info: { icon: Info, tone: 'info' as const, label: t('Thông tin') },
        warn: { icon: TriangleAlert, tone: 'warn' as const, label: t('Cảnh báo') },
        error: { icon: CircleAlert, tone: 'error' as const, label: t('Lỗi') },
      }[body.level];
    case 'warning':
      return { icon: TriangleAlert, tone: 'warn', label: t('Cảnh báo') };
    case 'query':
      return body.error
        ? { icon: CircleAlert, tone: 'error', label: t('Lỗi') }
        : { icon: Database, label: t('Câu hỏi dataset') };
    case 'keystore':
      return body.error
        ? { icon: CircleAlert, tone: 'error', label: t('Lỗi') }
        : { icon: Vault, label: t('Lượt gọi kho bí mật') };
    case 'testFailed':
      return { icon: FlaskConical, tone: 'error', label: t('Phép kiểm tra hỏng') };
    case 'scriptError':
      return { tone: 'error' };
    case 'traffic':
      return body.error ? { tone: 'error' } : {};
  }
}
