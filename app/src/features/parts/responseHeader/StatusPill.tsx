import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './StatusPill.module.css';

export type PillTone = 'ok' | 'info' | 'error' | 'plain';

export const httpTone = (status: number): PillTone => {
  if (status >= 400) return 'error';
  if (status >= 300) return 'info';
  return status >= 200 ? 'ok' : 'plain';
};

/** The pill's class, for places that only read and cannot be clicked. */
export const pillClass = (tone: PillTone) => clsx(styles.pill, styles[tone]);

/** The status code pill on the first row. */
export function StatusPill({
  tone,
  className,
  ...rest
}: ComponentProps<'button'> & { tone: PillTone }) {
  return <button type="button" className={clsx(pillClass(tone), className)} {...rest} />;
}
