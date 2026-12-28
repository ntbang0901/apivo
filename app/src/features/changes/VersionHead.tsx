import type { VersionView } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import styles from './changes.module.css';

export const momentOf = (at: number): string =>
  formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

/** Ai, lúc nào, với lời nhắn gì. */
export function VersionHead({ version }: { version: VersionView }) {
  const { at, author, title } = version;
  return (
    <p className={styles.head}>
      <time title={momentOf(at)} dateTime={new Date(at).toISOString()}>
        {formatAgo(at)}
      </time>
      <span className={styles.who}>{author ?? t('On this machine')}</span>
      {title && <span className={styles.message}>{title}</span>}
    </p>
  );
}
