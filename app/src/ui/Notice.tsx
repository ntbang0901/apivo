import clsx from 'clsx';
import { CircleAlert, CircleCheck, Info, type LucideIcon, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './Notice.module.css';

export type NoticeKind = 'info' | 'ok' | 'warn' | 'error';

export const NOTICE_ICONS: Record<NoticeKind, LucideIcon> = {
  info: Info,
  ok: CircleCheck,
  warn: TriangleAlert,
  error: CircleAlert,
};

interface BannerProps {
  kind?: NoticeKind;
  children: ReactNode;
  actions?: ReactNode;
}

/** Dải nhắc nằm ngay trên phần nội dung mà nó nói tới. */
export function Banner({ kind = 'info', children, actions }: BannerProps) {
  const Icon = NOTICE_ICONS[kind];
  return (
    <div role={kind === 'error' ? 'alert' : 'status'} className={clsx(styles.banner, styles[kind])}>
      <Icon size={15} aria-hidden className={styles.icon} />
      <div className={styles.words}>{children}</div>
      {actions && <div className={styles.actions}>{actions}</div>}
    </div>
  );
}

interface EmptyProps {
  icon?: LucideIcon;
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}

/** Chỗ trống có lời chỉ cho người dùng biết làm gì tiếp. */
export function EmptyState({ icon: Icon, title, children, actions }: EmptyProps) {
  return (
    <div className={styles.empty}>
      {Icon && <Icon size={26} strokeWidth={1.5} aria-hidden className={styles.picture} />}
      <div className={styles.title}>{title}</div>
      {children && <div className={styles.text}>{children}</div>}
      {actions && <div className={styles.buttons}>{actions}</div>}
    </div>
  );
}
