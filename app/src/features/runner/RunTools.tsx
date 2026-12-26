import { ChevronDown, FileDown, History, Play, RotateCw, Square, Terminal } from 'lucide-react';
import { useEffect } from 'react';
import { momentOf, useToday } from '@/features/parts/days';
import { formatNumber, t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { aimAt, resultList } from './aim';
import { exportMenu } from './files';
import { badRows } from './result/look';
import { type Loaded, readList, useRuns } from './runs';
import { openCommand } from './setup/CommandDialog';
import { candidatesIn, planOf } from './setup/plan';
import { SavedRuns } from './setup/SavedRuns';
import { canRunAgain, environmentOf, runAgain, runNow, runTab, stopRun } from './start';
import { changeTab, openSetup, type RunState } from './tab';
import { badOf, stateWords } from './words';

/** Bỏ cái bấm thứ hai của bấm đúp: nó rơi vào nút vừa hiện ra ở đúng chỗ đó và chạy thêm một lần nữa. */
const once =
  (work: () => unknown) =>
  ({ detail }: { detail: number }) => {
    if (detail < 2) void work();
  };

/** Nút trong trang của collection và folder. */
export function RunButton({ id }: { id: string }) {
  const keys = useShortcut('run.open');
  return (
    <Button
      size="sm"
      icon={Play}
      shortcut={keys}
      onClick={(event) => {
        if (event.altKey) once(() => runNow([id]))(event);
        else openSetup([id]);
      }}
    >
      {t('Chạy')}
    </Button>
  );
}

/** Các nút đầu trang khi đang chọn cách chạy. */
export function SetupTools({ id, state }: { id: string; state: RunState }) {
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
        onClick={once(() => runTab(id))}
      >
        {t('Chạy {count} request', { count: formatNumber(count) })}
      </Button>
    </>
  );
}

/** Các nút đầu trang khi đang xem một lần chạy. */
export function ResultTools({ id, loaded }: { id: string; loaded: Loaded }) {
  const { entry } = loaded;
  const again = useShortcut('run.again');
  const bad = badOf(entry.counts);
  if (entry.state === 'running') {
    return (
      <Button
        size="sm"
        icon={Square}
        onClick={() => {
          // Dừng xong thì nút này mất, mang theo cả con trỏ bàn phím.
          aimAt(resultList(entry.id));
          void stopRun(entry.id);
        }}
      >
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
          onClick={once(() => runAgain(id, loaded, badRows(loaded)))}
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
          title={sameEnvironment(loaded)}
          onClick={once(() => runAgain(id, loaded))}
        >
          {t('Chạy lại')}
        </Button>
      )}
    </>
  );
}

/** Nói trước rằng chạy lại vẫn dùng môi trường cũ, khi app đã sang môi trường khác. */
function sameEnvironment({ entry, setup }: Loaded): string | undefined {
  if (environmentOf(setup.config) === entry.environment) return undefined;
  return entry.environment
    ? t('Vẫn dùng môi trường {name} như lần này', { name: entry.environmentName })
    : t('Vẫn không dùng môi trường nào như lần này');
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
