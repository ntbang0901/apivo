import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { momentOf, useToday } from '../parts/days';
import { openFeed, useFeeds } from './feeds';
import { SendStatus } from './SendStatus';
import styles from './ViewingNotice.module.css';
import {
  restoreRequest,
  showNewest,
  showSendOrSay,
  stepSend,
  useDiffers,
  useViewing,
  type Viewing,
} from './viewing';

/** Nói rõ response đang hiện không phải của lần gửi vừa rồi. */
export function ViewingNotice({ id }: { id: string }) {
  const viewing = useViewing(id);
  const isBlank = useSends((state) => !state.reports[id] && !state.sending[id]);
  if (viewing) return <Old id={id} viewing={viewing} />;
  return isBlank ? <LastSend id={id} /> : null;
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
          <strong>{t('Bạn đang xem lần gửi lúc {moment}', { moment })}</strong>
          {!opened.bodySaved && (
            <div>{t('Body của lần này không được giữ lại, chỉ còn mã trạng thái và header.')}</div>
          )}
          {!exact && (
            <div>
              {t('Mật khẩu gõ thẳng trong request không đọc lại được, nên chỉ còn là ****.')}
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
              {t('Về bản mới nhất')}
            </Button>
          )}
          {differs && exact && (
            <Button size="sm" onClick={() => restoreRequest(id)}>
              {t('Khôi phục request')}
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
      label={isOlder ? t('Lần gửi cũ hơn') : t('Lần gửi mới hơn')}
      icon={isOlder ? ChevronLeft : ChevronRight}
      size="sm"
      shortcut={shortcut}
      onClick={() => void stepSend(id, by)}
    />
  );
}

/** Vừa mở lại app thì khung response trống, nhưng kết quả lần trước vẫn còn trong lịch sử. */
function LastSend({ id }: { id: string }) {
  const last = useFeeds((feeds) => feeds[id]?.entries[0]);
  const now = useToday();
  useEffect(() => void openFeed(id, { item: id }), [id]);
  if (!last) return null;
  return (
    <Banner>
      <div className={styles.line}>
        <div className={styles.words}>
          {t('Gửi lần gần nhất lúc {moment}', { moment: momentOf(last.at, now) })}{' '}
          <SendStatus entry={last} />
        </div>
        <div className={styles.actions}>
          <Button size="sm" onClick={() => void showSendOrSay(id, last.id)}>
            {t('Xem lại')}
          </Button>
        </div>
      </div>
    </Banner>
  );
}
