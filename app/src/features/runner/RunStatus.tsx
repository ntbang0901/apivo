import { Play } from 'lucide-react';
import { formatNumber, t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import styles from './RunTab.module.css';
import { useRuns } from './runs';
import { showRun } from './tab';
import { badOf } from './words';

/** Lần chạy còn dở, để thấy tiến độ khi đang làm việc ở tab khác. */
export function RunStatus() {
  const active = useRuns((runs) => runs.active);
  const [first] = active;
  if (!first) return null;
  const { done, planned } = first.counts;
  const bad = badOf(first.counts);
  const button = (
    <StatusButton
      icon={Play}
      title={t('Đang chạy {name}', { name: namedOr(first.name) })}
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
