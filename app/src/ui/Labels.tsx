import clsx from 'clsx';
import type { ReactNode } from 'react';
import styles from './Labels.module.css';

/** Method quen, và nhãn của những loại mục không phải HTTP. */
const KNOWN = ['get', 'post', 'put', 'patch', 'delete', 'head', 'options', 'ws'];
const SHORT: Record<string, string> = { DELETE: 'DEL', OPTIONS: 'OPT' };

interface MethodProps {
  method: string;
  short?: boolean;
  /** Bề ngang cố định, để tên của các dòng trong một danh sách thẳng cột. */
  column?: boolean;
}

export function MethodLabel({ method, short = false, column = false }: MethodProps) {
  const name = method.toUpperCase() || 'GET';
  const known = KNOWN.includes(name.toLowerCase()) ? name.toLowerCase() : 'other';
  return (
    <span
      className={clsx(styles.method, styles[known], short && styles.short, column && styles.column)}
      title={short ? name : undefined}
      data-method={name}
    >
      {short ? (SHORT[name] ?? name.slice(0, 5)) : name}
    </span>
  );
}

export type Tone = 'ok' | 'info' | 'warn' | 'error' | 'plain';

export function statusTone(status: number): Tone {
  if (status >= 500) return 'error';
  if (status >= 400) return 'warn';
  if (status >= 300) return 'info';
  return status >= 200 ? 'ok' : 'plain';
}

interface BadgeProps {
  tone?: Tone;
  children: ReactNode;
  title?: string;
}

export function Badge({ tone = 'plain', children, title }: BadgeProps) {
  return (
    <span className={clsx(styles.badge, styles[`tone-${tone}`])} title={title}>
      {children}
    </span>
  );
}

export function StatusBadge({ status, reason }: { status: number; reason?: string }) {
  return (
    <Badge tone={statusTone(status)}>
      {/* 0 là response mẫu mà đặc tả không ghi mã. */}
      {status || '–'}
      {reason && ` ${reason}`}
    </Badge>
  );
}
