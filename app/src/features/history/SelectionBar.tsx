import { Ellipsis, Square, X } from 'lucide-react';
import { t } from '@/i18n';
import { sendMenu } from '@/shell/registry';
import { Button, IconButton } from '@/ui/Button';
import { Spinner } from '@/ui/Spinner';
import { entriesOf } from './actions';
import { useFeeds } from './feeds';
import styles from './HistoryView.module.css';
import { type Work, worksFor } from './menu';
import { stopResending, useResending } from './resend';
import { select, useHistoryView } from './view';

/** Việc làm được với nhiều dòng, hiện ra khi đã chọn từ hai dòng trở lên. */
export function SelectionBar() {
  const selected = useHistoryView((state) => state.selected);
  // Ghim hay xóa ở nơi khác thì tên nút ở đây cũng phải đổi theo.
  useFeeds();
  useResending();
  const entries = selected.size > 1 ? entriesOf(selected) : [];
  if (entries.length < 2) return null;
  return (
    <div role="toolbar" aria-label={t('Actions for the selected rows')} className={styles.bar}>
      <span className={styles.words}>
        {t('{count} {count:row|rows}', { count: entries.length })}
      </span>
      {[...sendMenu(entries), ...Object.values<Work>(worksFor(entries))].map(
        ({ label, icon, disabled, onSelect }) => (
          <IconButton
            key={label}
            label={label}
            icon={icon ?? Ellipsis}
            size="sm"
            disabled={disabled}
            onClick={onSelect}
          />
        ),
      )}
      <IconButton label={t('Clear selection')} icon={X} size="sm" onClick={() => select([])} />
    </div>
  );
}

export function ResendingBar() {
  const now = useResending((state) => state.now);
  if (!now) return null;
  return (
    <div role="status" className={styles.bar}>
      <Spinner size={14} />
      <span className={styles.words}>
        {t('Resending {number}/{total}', { number: now.done + 1, total: now.total })}
      </span>
      <Button size="sm" icon={Square} onClick={() => void stopResending()}>
        {t('Stop')}
      </Button>
    </div>
  );
}
