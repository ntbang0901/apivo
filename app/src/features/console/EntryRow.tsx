import clsx from 'clsx';
import {
  ChevronRight,
  CircleAlert,
  FlaskConical,
  Info,
  type LucideIcon,
  TriangleAlert,
} from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import type { ConsoleBody, ConsoleEntry, TrafficSource } from '@/engine/api';
import { HopDetails, HopRow } from '@/features/parts/HopDetails';
import { formatDate, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { ValueTree } from '@/ui/ValueTree';
import styles from './EntryRow.module.css';

interface Props {
  entry: ConsoleEntry;
  open: boolean;
  onToggle: () => void;
}

const TIME = { hour: '2-digit', minute: '2-digit', second: '2-digit' } as const;

export function EntryRow({ entry, open, onToggle }: Props) {
  const { body, at, item, name } = entry;
  const canOpen = useTree(({ nodes }) => Boolean(item && nodes[item]));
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
        <time className={styles.time} dateTime={new Date(at).toISOString()}>
          {formatDate(at, TIME)}
        </time>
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
        {name && (
          <button
            type="button"
            className={styles.source}
            disabled={!canOpen}
            onClick={() => item && openItem(item)}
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

function Message({ body }: { body: ConsoleBody }): ReactNode {
  switch (body.type) {
    case 'log':
      return body.values.map((value, index) => (
        <span key={index} className={styles.value}>
          <ValueTree value={value} bare />
        </span>
      ));
    case 'warning':
      return body.text;
    case 'scriptError':
      return (
        <>
          <span className={styles.about}>
            {body.problem.phase === 'beforeRequest'
              ? t('Script trước khi gửi của {owner}', { owner: body.problem.owner })
              : t('Script sau khi nhận của {owner}', { owner: body.problem.owner })}
          </span>{' '}
          {body.problem.name}: {body.problem.message}
        </>
      );
    case 'testFailed':
      return (
        <>
          {body.test.name}
          {body.test.message && <span className={styles.about}>: {body.test.message}</span>}
        </>
      );
    case 'traffic':
      return <Traffic {...body} />;
  }
}

function Traffic({ hops, error, source }: Extract<ConsoleBody, { type: 'traffic' }>) {
  const last = hops.at(-1);
  const total = hops.reduce((sum, { timings }) => sum + timings.total, 0);
  return (
    <span className={styles.traffic}>
      {last && <MethodLabel method={last.method} />}
      <span className={styles.url}>{last?.url}</span>
      {last?.response && <StatusBadge status={last.response.status} />}
      {error && <span className={styles.failure}>{error.message}</span>}
      {hops.length > 0 && <span className={styles.about}>{formatMs(total)}</span>}
      {source !== 'request' && <span className={styles.about}>{sourceName(source)}</span>}
      {hops.length > 1 && (
        <span className={styles.about}>{t('{count} lượt', { count: hops.length })}</span>
      )}
    </span>
  );
}

const sourceName = (source: TrafficSource) =>
  ({
    request: '',
    login: t('để đăng nhập'),
    script: t('do script gửi'),
    nested: t('do script chạy một request khác'),
  })[source];

function Details({ body }: { body: ConsoleBody }) {
  if (body.type === 'scriptError') {
    return <pre className={clsx(styles.stack, 'selectable')}>{body.problem.stack}</pre>;
  }
  if (body.type !== 'traffic') return null;
  const [only] = body.hops;
  if (only && body.hops.length === 1) return <HopDetails hop={only} withReceivedBody />;
  return body.hops.map((hop, index) => <HopRow key={index} hop={hop} open={false} />);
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
    case 'testFailed':
      return { icon: FlaskConical, tone: 'error', label: t('Phép kiểm tra hỏng') };
    case 'scriptError':
      return { tone: 'error' };
    case 'traffic':
      return body.error ? { tone: 'error' } : {};
  }
}
