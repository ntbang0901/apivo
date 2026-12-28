import { useEffect, useState } from 'react';
import type { DatasetLook, SourceDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import styles from './AddSourceDialog.module.css';
import { PreviewTable } from './PreviewTable';
import { readOptionsOf } from './ReadDialog';

/** Đọc vài chục dòng đầu nhanh hơn nạp cả file nhiều lần, nên file lớn vẫn thấy dữ liệu ngay. */
export function EarlyRows({ source }: { source: SourceDoc }) {
  const [look, setLook] = useState<DatasetLook | null>(null);
  useEffect(() => {
    let stale = false;
    call('dataset.look', { path: source.path, options: readOptionsOf(source) }).then(
      (found) => !stale && setLook(found),
      // Câu đang chạy sẽ báo lỗi của chính nó.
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
