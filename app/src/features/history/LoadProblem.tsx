import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { refreshFeed } from './feeds';
import styles from './LoadProblem.module.css';

/** Đọc lại không được nhưng các dòng cũ vẫn còn xem được, nên chỉ báo ở cuối danh sách. */
export function LoadProblem({ feed, problem }: { feed: string; problem: string }) {
  return (
    <div role="alert" className={styles.failed}>
      <span>{t("Couldn't load the history: {problem}", { problem })}</span>
      <Button size="sm" onClick={() => void refreshFeed(feed)}>
        {t('Try again')}
      </Button>
    </div>
  );
}
