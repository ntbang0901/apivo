import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { openQuestions } from './QuestionDialog';
import { isLinked, useSync } from './state';
import styles from './sync.module.css';
import { statusOf } from './words';

/** Where sync stands, in the status bar. Shows nothing when not connected. */
export function SyncStatus() {
  const state = useSync((sync) => sync.state);
  if (!isLinked(state)) return null;
  const { icon: Icon, text, alert, spinning } = statusOf(state);
  // Vanished items come before places to choose, like the sentence in `statusOf`.
  const asks = state.questions > 0 && state.why !== 'removals';
  const open = () => {
    if (asks) void openQuestions();
    else showArea('sidebar', 'sync');
  };
  return (
    <StatusButton title={asks ? t('Resolve conflicts') : t('Open Sync')} onClick={open}>
      <Icon size={13} aria-hidden className={spinning ? styles.spin : alert ? styles.alert : ''} />
      <span>{text}</span>
    </StatusButton>
  );
}
