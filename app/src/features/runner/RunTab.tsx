import { ChevronDown, FileDown, History, Play, RotateCw, Square, Terminal } from 'lucide-react';
import { useEffect } from 'react';
import { momentOf, useToday } from '@/features/parts/days';
import { formatNumber, t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import type { TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { exportMenu } from './files';
import styles from './RunTab.module.css';
import { badRows } from './result/look';
import { Results } from './result/Results';
import { type Loaded, readList, useRuns } from './runs';
import { openCommand } from './setup/CommandDialog';
import { candidatesIn, planOf } from './setup/plan';
import { SavedRuns } from './setup/SavedRuns';
import { Setup } from './setup/Setup';
import { canRunAgain, runAgain, runTab, stopRun } from './start';
import { changeTab, nameFor, type RunState, stateOf, useRunTab } from './tab';
import { badOf, stateWords } from './words';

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

function SetupTools({ id, state }: { id: string; state: RunState }) {
  const { targets, config } = state;
  const nodes = useTree((tree) => tree.nodes);
  const skipped = new Set(config.skip);
  const count = planOf(candidatesIn(targets, nodes), config).filter(
    ({ node }) => !skipped.has(node.id),
  ).length;
  const keys = useShortcut('run.open');
  return (
    <>
      <SavedRuns tab={id} />
      <Button size="sm" icon={Terminal} onClick={() => openCommand(state)}>
        {t('Lệnh cho CI')}
      </Button>
      <Button
        variant="primary"
        size="sm"
        icon={Play}
        disabled={!count}
        shortcut={keys}
        onClick={() => void runTab(id)}
      >
        {t('Chạy {count} request', { count: formatNumber(count) })}
      </Button>
    </>
  );
}

function ResultTools({ id, loaded }: { id: string; loaded: Loaded }) {
  const { entry } = loaded;
  const again = useShortcut('run.again');
  const bad = badOf(entry.counts);
  if (entry.state === 'running') {
    return (
      <Button size="sm" icon={Square} onClick={() => void stopRun(entry.id)}>
        {t('Dừng')}
      </Button>
    );
  }
  const can = canRunAgain(loaded);
  return (
    <>
      <OtherRuns id={id} loaded={loaded} />
      <Menu align="end" items={exportMenu(entry)}>
        <Button size="sm" icon={FileDown}>
          {t('Xuất')}
        </Button>
      </Menu>
      {can && bad > 0 && (
        <Button
          size="sm"
          icon={RotateCw}
          onClick={() => void runAgain(id, loaded, badRows(loaded))}
        >
          {t('Chạy lại {count} cái hỏng', { count: formatNumber(bad) })}
        </Button>
      )}
      {can && (
        <Button
          variant="primary"
          size="sm"
          icon={RotateCw}
          shortcut={again}
          onClick={() => void runAgain(id, loaded)}
        >
          {t('Chạy lại')}
        </Button>
      )}
    </>
  );
}

const MOST = 12;

/** Chuyển nhanh sang lần chạy khác của cùng những thứ này. */
function OtherRuns({ id, loaded: { entry } }: { id: string; loaded: Loaded }) {
  const list = useRuns((runs) => runs.list);
  const today = useToday();
  useEffect(() => {
    if (!list) void readList().catch(() => {});
  }, [list]);
  const key = entry.targets.toSorted().join();
  const same = (list ?? []).filter(({ targets }) => targets.toSorted().join() === key);
  const items = (): MenuEntry[] => [
    ...same.slice(0, MOST).map((one) => {
      const { label, icon } = stateWords(one);
      return {
        label: momentOf(one.at, today),
        icon,
        hint: label,
        checked: one.id === entry.id,
        onSelect: () => changeTab(id, { shown: one.id, view: 'result' }),
      };
    }),
    '-',
    { label: t('Tất cả lần chạy'), icon: History, onSelect: () => runCommand('run.list') },
  ];
  if (same.length < 2) {
    return (
      <IconButton
        label={t('Tất cả lần chạy')}
        icon={History}
        size="sm"
        onClick={() => runCommand('run.list')}
      />
    );
  }
  return (
    <Menu align="end" items={items}>
      <Button size="sm" icon={History}>
        {t('Các lần chạy')}
        <ChevronDown size={12} aria-hidden />
      </Button>
    </Menu>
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
        className={words ? styles[words.tone] : undefined}
      />
      <span>{t('Chạy {name}', { name: nameFor(id, entry) })}</span>
    </>
  );
}

export const runName = ({ id }: TabData): string =>
  t('Chạy {name}', {
    name: nameFor(id, useRuns.getState().opened[stateOf(id).shown ?? -1]?.entry),
  });
