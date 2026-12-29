import { useEffect, useState } from 'react';
import type { DatasetLook, SourceDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import styles from './AddSourceDialog.module.css';
import { PreviewTable } from './PreviewTable';
import { readOptionsOf } from './ReadDialog';

/**
 * Reading the first few dozen rows is many times faster than loading the whole file, so large files show data
 * at once.
 */
export function EarlyRows({ source }: { source: SourceDoc }) {
  const [look, setLook] = useState<DatasetLook | null>(null);
  useEffect(() => {
    let stale = false;
    call('dataset.look', { path: source.path, options: readOptionsOf(source) }).then(
      (found) => !stale && setLook(found),
      // The running query will report its own error.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [source]);

  return (
    look && (
      <div className={styles.early}>
        <p className={styles.note}>
          {t('Previewing the first {count} {count:row|rows}.', {
            count: formatNumber(look.rows.length),
          })}
        </p>
        <PreviewTable look={look} shown={look.rows.length} />
      </div>
    )
  );
}
