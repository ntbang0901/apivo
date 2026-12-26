import clsx from 'clsx';
import { Play } from 'lucide-react';
import { t } from '@/i18n';
import type { TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import styles from './RunTab.module.css';
import { ResultTools, SetupTools } from './RunTools';
import { Results } from './result/Results';
import { useRuns } from './runs';
import { Setup } from './setup/Setup';
import { changeTab, nameFor, stateOf, useRunTab } from './tab';
import { stateWords } from './words';

/** Chạy nhiều request một lượt: chọn cách chạy, rồi xem kết quả ngay ở đó. */
export function RunTab({ tab: { id } }: { tab: TabData }) {
  const state = useRunTab(id);
  const { shown } = state;
  const loaded = useRuns(({ opened }) => opened[shown ?? -1]);
  const nodes = useTree((tree) => tree.nodes);
  // Kết quả nhập từ file thì không có gì để cấu hình.
  const canSetUp = state.targets.some((target) => nodes[target]);
  const view = shown === null ? 'setup' : canSetUp ? state.view : 'result';
  return (
    <div className={styles.tab}>
      <header className={styles.head}>
        <h2 className={styles.name}>{nameFor(id, loaded?.entry)}</h2>
        {shown !== null && canSetUp && (
          <Segmented
            label={t('Đang xem')}
            value={view}
            options={[
              { value: 'setup', label: t('Cấu hình') },
              { value: 'result', label: t('Kết quả§của một lần chạy') },
            ]}
            onChange={(view) => changeTab(id, { view })}
          />
        )}
        <div className={styles.tools}>
          {view === 'setup' && canSetUp && <SetupTools id={id} state={state} />}
          {view === 'result' && loaded && <ResultTools id={id} loaded={loaded} />}
        </div>
      </header>
      {view === 'result' && shown !== null && <Results tab={id} run={shown} />}
      {view === 'setup' &&
        (canSetUp ? (
          <Setup tab={id} />
        ) : (
          <EmptyState title={t('Không còn gì để chạy')}>
            {t('Collection hay request của tab này đã bị xóa.')}
          </EmptyState>
        ))}
    </div>
  );
}

export function RunLabel({ tab: { id } }: { tab: TabData }) {
  const { shown, view } = useRunTab(id);
  const entry = useRuns(({ opened, active, list }) =>
    shown === null
      ? undefined
      : (active.find((run) => run.id === shown) ??
        opened[shown]?.entry ??
        list?.find((run) => run.id === shown)),
  );
  useTree((state) => state.nodes);
  const words = entry && view === 'result' ? stateWords(entry) : null;
  const Icon = words?.icon ?? Play;
  return (
    <>
      <Icon
        size={14}
        role={words ? 'img' : undefined}
        aria-hidden={!words}
        aria-label={words?.label}
        className={clsx(styles.icon, words && styles[words.tone])}
      />
      <span className={styles.label}>{t('Chạy {name}', { name: nameFor(id, entry) })}</span>
    </>
  );
}

export const runName = ({ id }: TabData): string =>
  t('Chạy {name}', {
    name: nameFor(id, useRuns.getState().opened[stateOf(id).shown ?? -1]?.entry),
  });
