import { CircleArrowUp } from 'lucide-react';
import { useEffect } from 'react';
import { shownVersion } from '@/brand/name';
import { formatNumber, t } from '@/i18n';
import { Tooltip } from '@/ui/Tooltip';
import { openUpdate } from './open';
import { restartToUpdate, useUpdates } from './state';
import styles from './UpdateButton.module.css';
import { watchForUpdates } from './watch';

/** Draws nothing, only keeps checking for new versions while the window is open. */
export function UpdateWatch() {
  useEffect(watchForUpdates, []);
  return null;
}

/** The title bar button. Shows only when there is a new version, and stays until updated. */
export function UpdateButton() {
  const { stage, news, percent } = useUpdates();
  if (!news) return null;
  const isReady = stage === 'ready' || stage === 'leaving';
  const isLoading = stage === 'loading';
  const title = isReady
    ? t('Restart to finish updating. Unsaved changes are kept.')
    : t('{app} {version} is available', { version: shownVersion(news.version) });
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
              ? t('Restart to update')
              : t('Update')}
        </span>
        {isLoading && (
          <span className={styles.done} style={{ transform: `scaleX(${percent / 100})` }} />
        )}
      </button>
    </Tooltip>
  );
}
