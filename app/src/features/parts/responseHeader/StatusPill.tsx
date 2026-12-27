import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './StatusPill.module.css';

export type PillTone = 'ok' | 'info' | 'error' | 'plain';

export const httpTone = (status: number): PillTone => {
  if (status >= 400) return 'error';
  if (status >= 300) return 'info';
  return status >= 200 ? 'ok' : 'plain';
};

/** Lớp của viên, cho chỗ chỉ đọc chứ không bấm được. */
export const pillClass = (tone: PillTone) => clsx(styles.pill, styles[tone]);

/** Viên mã trạng thái trên hàng đầu. */
export function StatusPill({
  tone,
  className,
  ...rest
}: ComponentProps<'button'> & { tone: PillTone }) {
  return <button type="button" className={clsx(pillClass(tone), className)} {...rest} />;
}
