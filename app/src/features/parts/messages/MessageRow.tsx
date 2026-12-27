import clsx from 'clsx';
import { ArrowDownLeft, ArrowUpRight, Dot, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import type { MessageRow, MessageSide } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { secondOf } from '../days';
import styles from './Messages.module.css';

const SIDES: Record<MessageSide, { icon: LucideIcon; name: () => string }> = {
  received: { icon: ArrowDownLeft, name: () => t('Tin nhận') },
  sent: { icon: ArrowUpRight, name: () => t('Tin gửi') },
  other: { icon: Dot, name: () => t('Việc của kết nối') },
};

export const sideName = (side: MessageSide): string => SIDES[side].name();

export const plainTags = (tags: [string, string][]): ReactNode =>
  tags.map(([name, value], index) => (
    <span key={index} className={styles.tag}>
      {value ? `${name}: ${value}` : name}
    </span>
  ));

interface Props {
  row: MessageRow;
  tags: (tags: [string, string][]) => ReactNode;
}

/** Những cột của một dòng: chiều, giờ, nhãn, thẻ, đoạn đầu, trạng thái, cỡ. */
export function RowContent({ row, tags }: Props) {
  const Icon = SIDES[row.side].icon;
  return (
    <>
      <span className={clsx(styles.side, styles[row.side])} title={sideName(row.side)}>
        <Icon size={14} aria-hidden />
        <span className="sr-only">{sideName(row.side)}</span>
      </span>
      <span className={styles.time}>{secondOf(row.at, true)}</span>
      {row.label && <span className={styles.label}>{row.label}</span>}
      {tags(row.tags)}
      <span className={styles.preview}>{row.preview}</span>
      {row.state && <span className={styles.state}>{row.state}</span>}
      {row.side !== 'other' && <span className={styles.size}>{formatBytes(row.size)}</span>}
    </>
  );
}
