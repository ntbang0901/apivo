import { CircleArrowUp } from 'lucide-react';
import { useEffect } from 'react';
import { shownVersion } from '@/brand/name';
import { formatNumber, t } from '@/i18n';
import { Tooltip } from '@/ui/Tooltip';
import { openUpdate } from './open';
import { restartToUpdate, useUpdates } from './state';
import styles from './UpdateButton.module.css';
import { watchForUpdates } from './watch';

/** Không vẽ gì, chỉ giữ việc hỏi bản mới chạy suốt lúc cửa sổ còn mở. */
export function UpdateWatch() {
  useEffect(watchForUpdates, []);
  return null;
}

/** Nút trên thanh tiêu đề. Chỉ hiện khi có bản mới, và còn đó tới khi cập nhật xong. */
export function UpdateButton() {
  const { stage, news, percent } = useUpdates();
  if (!news) return null;
  const isReady = stage === 'ready' || stage === 'leaving';
  const isLoading = stage === 'loading';
  const title = isReady
    ? t('Mở lại app để dùng bản mới. Chữ chưa lưu được giữ nguyên.')
    : t('Đã có {app} {version}', { version: shownVersion(news.version) });
  return (
    <Tooltip content={title}>
      <button
        type="button"
        className={styles.button}
        disabled={stage === 'leaving'}
        onClick={isReady ? () => void restartToUpdate() : openUpdate}
      >
        <CircleArrowUp size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        <span className={isLoading ? styles.percent : styles.name}>
          {isLoading
            ? t('{percent}%', { percent: formatNumber(percent) })
            : isReady
              ? t('Mở lại để cập nhật')
              : t('Cập nhật')}
        </span>
        {isLoading && (
          <span className={styles.done} style={{ transform: `scaleX(${percent / 100})` }} />
        )}
      </button>
    </Tooltip>
  );
}
