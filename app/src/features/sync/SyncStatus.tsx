import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { openQuestions } from './QuestionDialog';
import { isLinked, useSync } from './state';
import styles from './sync.module.css';
import { statusOf } from './words';

/** Đồng bộ tới đâu rồi, ở thanh dưới. Chưa nối thì không hiện gì. */
export function SyncStatus() {
  const state = useSync((sync) => sync.state);
  if (!isLinked(state)) return null;
  const { icon: Icon, text, alert, spinning } = statusOf(state);
  // Mục biến mất đứng trước chỗ cần chọn, như câu chữ ở `statusOf`.
  const asks = state.questions > 0 && state.why !== 'removals';
  const open = () => {
    if (asks) void openQuestions();
    else showArea('sidebar', 'sync');
  };
  return (
    <StatusButton title={asks ? t('Xem chỗ cần chọn') : t('Mở mục Đồng bộ')} onClick={open}>
      <Icon size={13} aria-hidden className={spinning ? styles.spin : alert ? styles.alert : ''} />
      <span>{text}</span>
    </StatusButton>
  );
}
