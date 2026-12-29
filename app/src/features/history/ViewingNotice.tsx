import { ChevronLeft, ChevronRight } from 'lucide-react';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { momentOf, useToday } from '../parts/days';
import styles from './ViewingNotice.module.css';
import {
  restoreRequest,
  showNewest,
  stepSend,
  useDiffers,
  useNews,
  useViewing,
  type Viewing,
} from './viewing';

/**
 * Says plainly that the response shown is not from the last send, when there is something to warn about or
 * do. Reviewing the latest only needs the send time on the first row.
 */
export function ViewingNotice({ id }: { id: string }) {
  const viewing = useViewing(id);
  const hasNews = useNews(id);
  return viewing && hasNews ? <Old id={id} viewing={viewing} /> : null;
}

function Old({ id, viewing }: { id: string; viewing: Viewing }) {
  const { opened, latest, isNewest } = viewing;
  const { entry, exact } = opened.request;
  const { at } = opened.report;
  const differs = useDiffers(id);
  const moment = momentOf(at, useToday());
  return (
    <Banner>
      <div className={styles.line}>
        <div className={styles.words}>
          <strong>{t("You're viewing the send at {moment}", { moment })}</strong>
          {!opened.bodySaved && (
            <div>{t("This send's body wasn't kept, only the status and headers.")}</div>
          )}
          {!exact && (
            <div>
              {t(
                "Passwords typed directly in the request can't be read back, so only **** is left.",
              )}
            </div>
          )}
        </div>
        <div className={styles.actions}>
          {entry.item && (
            <>
              <Step id={id} by={1} />
              <Step id={id} by={-1} />
            </>
          )}
          {(latest || !isNewest) && (
            <Button size="sm" onClick={() => void showNewest(id)}>
              {t('Back to newest')}
            </Button>
          )}
          {differs && exact && (
            <Button size="sm" onClick={() => restoreRequest(id)}>
              {t('Restore request')}
            </Button>
          )}
        </div>
      </div>
    </Banner>
  );
}

function Step({ id, by }: { id: string; by: 1 | -1 }) {
  const isOlder = by > 0;
  const shortcut = useShortcut(isOlder ? 'history.older' : 'history.newer');
  return (
    <IconButton
      label={isOlder ? t('Older send') : t('Newer send')}
      icon={isOlder ? ChevronLeft : ChevronRight}
      size="sm"
      shortcut={shortcut}
      onClick={() => void stepSend(id, by)}
    />
  );
}
