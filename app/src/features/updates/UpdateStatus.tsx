import { CircleArrowUp } from 'lucide-react';
import { useEffect } from 'react';
import { formatNumber, t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { openUpdate } from './open';
import { useUpdates } from './state';
import { watchForUpdates } from './watch';

/** Không vẽ gì, chỉ giữ việc hỏi bản mới chạy suốt lúc cửa sổ còn mở. */
export function UpdateWatch() {
  useEffect(watchForUpdates, []);
  return null;
}

/** Chỉ hiện khi có bản mới, và còn đó tới khi cập nhật xong. */
export function UpdateStatus() {
  const { stage, news, percent } = useUpdates();
  if (!news) return null;
  const { version } = news;
  return (
    <StatusButton icon={CircleArrowUp} title={t('Xem bản mới và cập nhật')} onClick={openUpdate}>
      {stage === 'loading'
        ? t('Đang tải, {percent}%', { percent: formatNumber(percent) })
        : stage === 'ready'
          ? t('Mở lại để cập nhật')
          : t('Cập nhật lên {version}', { version })}
    </StatusButton>
  );
}
