import { CircleHelp, Play } from 'lucide-react';
import { formatNumber, t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import styles from './RunTab.module.css';
import { useRuns } from './runs';
import { showRun } from './tab';
import { answerWaiting, useWaiting, waitingWords } from './waiting';
import { badOf } from './words';

/** A run still in progress, to see it while working in another tab. */
export function RunStatus() {
  const active = useRuns((runs) => runs.active);
  const [asked] = useWaiting(active.map(({ id }) => id));
  const [first] = active;
  if (!first) return null;
  if (asked) {
    return (
      <StatusButton icon={CircleHelp} title={waitingWords(asked)} onClick={answerWaiting}>
        <strong className={styles.warn}>{t('Waiting for your answer')}</strong>
      </StatusButton>
    );
  }
  const { done, planned } = first.counts;
  const bad = badOf(first.counts);
  const button = (
    <StatusButton
      icon={Play}
      title={t('Running {name}', { name: namedOr(first.name) })}
      onClick={() => active.length === 1 && showRun(first.id)}
    >
      {active.length > 1
        ? t('{count} runs going', { count: active.length })
        : t('Running {done}/{total}', {
            done: formatNumber(done),
            total: formatNumber(planned),
          })}
      {bad > 0 && active.length === 1 && (
        <strong className={styles.error}>
          {t('{count} failed', { count: formatNumber(bad) })}
        </strong>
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
