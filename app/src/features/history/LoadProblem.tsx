import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { refreshFeed } from './feeds';
import styles from './LoadProblem.module.css';

/** A failed reread still leaves the old rows viewable, so it is only noted at the end of the list. */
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
