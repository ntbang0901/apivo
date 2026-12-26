import { CircleHelp, Play } from 'lucide-react';
import { formatNumber, t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { showAsks } from '@/state/asks';
import { Menu } from '@/ui/Menu';
import styles from './RunTab.module.css';
import { useRuns } from './runs';
import { showRun } from './tab';
import { useWaiting, waitingWords } from './waiting';
import { badOf } from './words';

/** Lần chạy còn dở, để thấy tiến độ khi đang làm việc ở tab khác. */
export function RunStatus() {
  const active = useRuns((runs) => runs.active);
  const waiting = useWaiting(active.map(({ id }) => id));
  const [first] = active;
  const [asked] = waiting;
  if (!first) return null;
  if (asked?.run != null) {
    const { run } = asked;
    return (
      <StatusButton
        icon={CircleHelp}
        title={waitingWords(asked)}
        onClick={() => {
          showRun(run);
          showAsks(waiting);
        }}
      >
        <strong className={styles.warn}>{t('Đang chờ bạn trả lời')}</strong>
      </StatusButton>
    );
  }
  const { done, planned } = first.counts;
  const bad = badOf(first.counts);
  const button = (
    <StatusButton
      icon={Play}
      title={t('Đang chạy {name}', { name: first.name })}
      onClick={() => active.length === 1 && showRun(first.id)}
    >
      {active.length > 1
        ? t('Đang chạy {count} lần', { count: active.length })
        : t('Đang chạy {done}/{total}', {
            done: formatNumber(done),
            total: formatNumber(planned),
          })}
      {bad > 0 && active.length === 1 && (
        <strong className={styles.error}>{t('{count} hỏng', { count: formatNumber(bad) })}</strong>
      )}
    </StatusButton>
  );
  if (active.length === 1) return button;
  return (
    <Menu
      side="top"
      items={active.map(({ id, name, counts }) => ({
        label: name,
        hint: `${formatNumber(counts.done)}/${formatNumber(counts.planned)}`,
        onSelect: () => showRun(id),
      }))}
    >
      <span>{button}</span>
    </Menu>
  );
}
