import { ChevronsDown, ChevronsUp, FileUp, History, Play, RotateCw, Square } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { isInTree, pickedItems } from '@/state/picked';
import { openTab, useTabs } from '@/state/tabs';
import { GLOBALS, nodeOf, outermost, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import type { MenuEntry } from '@/ui/Menu';
import { english } from './english';
import { importRun } from './files';
import { RunList } from './history/RunList';
import { leaveRuns } from './leaving';
import './notify';
import { RunStatus } from './RunStatus';
import { RunLabel, RunTab, runName } from './RunTab';
import { goToBad } from './result/look';
import { type Loaded, useRuns } from './runs';
import { Options } from './setup/Options';
import { canRunAgain, runAgain, runNow, runTab, startRun, stopRun } from './start';
import { changeTab, openSetup, stateOf, TYPE, tabFor } from './tab';

const LIST = 'runs';

/** Tab chạy đang mở và kết quả đang hiện trong đó. */
function activeRun(): { tab: string; run: Loaded | null } | null {
  const { active } = useTabs.getState();
  if (active?.type !== TYPE) return null;
  const { shown, view } = stateOf(active.id);
  return { tab: active.id, run: view === 'result' ? (runOf(shown) ?? null) : null };
}

const runOf = (id: number | null) => useRuns.getState().opened[id ?? -1];

const canRun = (node: TreeNode | undefined): node is TreeNode =>
  node !== undefined && node.id !== GLOBALS && node.kind !== 'environment';

/**
 * Thứ được chạy khi bấm phím: những dòng đang chọn trong cây khi con trỏ ở đó, không thì phần tử của tab
 * đang mở, và cuối cùng là collection duy nhất của workspace.
 */
function wantedTargets(): string[] {
  const { active } = useTabs.getState();
  const picked = pickedItems().filter((id) => canRun(nodeOf(id)));
  if (isInTree() && picked.length) return outermost(picked);
  const node = active?.type === 'item' ? nodeOf(active.id) : undefined;
  if (canRun(node)) return [node.id];
  const { collections } = useTree.getState();
  return picked.length ? outermost(picked) : collections.length === 1 ? collections : [];
}

function runEntries(nodes: TreeNode[]): MenuEntry[] {
  if (!nodes.length || !nodes.every(canRun)) return [];
  const ids = outermost(nodes.map(({ id }) => id));
  return [
    { label: t('Chạy…'), icon: Play, onSelect: () => openSetup(ids) },
    { label: t('Chạy ngay'), onSelect: () => void runNow(ids) },
  ];
}

function RunButton({ id }: { id: string }) {
  const keys = useShortcut('run.open');
  return (
    <Button
      size="sm"
      icon={Play}
      shortcut={keys}
      onClick={({ altKey }) => (altKey ? void runNow([id]) : openSetup([id]))}
    >
      {t('Chạy')}
    </Button>
  );
}

const step = (by: 1 | -1) => () => {
  const run = activeRun()?.run;
  if (run) goToBad(run.entry.id, by);
};
const hasBad = () => {
  const counts = activeRun()?.run?.entry.counts;
  return counts !== undefined && counts.failed + counts.errors > 0;
};

function RunsLabel() {
  return (
    <>
      <History size={14} aria-hidden />
      <span>{t('Các lần chạy')}</span>
    </>
  );
}

export const runner: Feature = {
  id: 'runner',
  english,
  tabs: [
    { type: TYPE, component: RunTab, label: RunLabel, name: runName, leave: leaveRuns },
    {
      type: LIST,
      component: () => <RunList />,
      label: RunsLabel,
      name: () => t('Các lần chạy'),
    },
  ],
  status: [
    {
      id: 'runs',
      title: () => t('Lần chạy collection'),
      side: 'left',
      order: 20,
      component: RunStatus,
    },
  ],
  runWays: [
    {
      id: 'check',
      title: () => t('Kiểm tra từng request'),
      order: 10,
      options: Options,
      run: startRun,
    },
  ],
  groupTools: [{ id: 'run', order: 10, component: RunButton }],
  groupSections: [
    {
      id: LIST,
      title: () => t('Các lần chạy'),
      order: 70,
      component: ({ id }) => <RunList within={id} />,
    },
  ],
  itemMenus: [{ id: 'run', order: 5, entries: runEntries }],
  commands: [
    {
      id: 'run.open',
      title: () => t('Chạy collection'),
      shortcut: 'Mod+Shift+R',
      icon: Play,
      menu: ['request', 300],
      enabled: () => activeRun() !== null || wantedTargets().length > 0,
      run: () => {
        const open = activeRun();
        const targets = wantedTargets();
        // Đang chọn thứ khác trong cây thì phím này là để chạy thứ đó, không phải tab đang mở.
        const wantsOther = isInTree() && targets.length > 0 && tabFor(targets) !== open?.tab;
        if (open && !wantsOther)
          return stateOf(open.tab).view === 'setup'
            ? runTab(open.tab)
            : changeTab(open.tab, { view: 'setup' });
        if (targets.length) openSetup(targets);
      },
    },
    {
      id: 'run.now',
      title: () => t('Chạy ngay theo cấu hình lần trước'),
      icon: Play,
      menu: ['request', 301],
      enabled: () => wantedTargets().length > 0,
      run: () => {
        const targets = wantedTargets();
        if (targets.length) return runNow(targets);
      },
    },
    {
      id: 'run.again',
      title: () => t('Chạy lại lần đang xem'),
      icon: RotateCw,
      menu: ['request', 302],
      enabled: () => {
        const run = activeRun()?.run;
        return Boolean(run && run.entry.state !== 'running' && canRunAgain(run));
      },
      run: () => {
        const open = activeRun();
        if (open?.run) return runAgain(open.tab, open.run);
      },
    },
    {
      id: 'run.stop',
      title: () => t('Dừng lần chạy collection'),
      icon: Square,
      menu: ['request', 303],
      enabled: () => useRuns.getState().active.length > 0,
      run: () => {
        const { active } = useRuns.getState();
        const shown = activeRun()?.run?.entry.id;
        const run = active.find(({ id }) => id === shown) ?? active[0];
        if (run) return stopRun(run.id);
      },
    },
    {
      id: 'run.nextFailure',
      title: () => t('Tới request hỏng kế tiếp'),
      shortcut: 'F8',
      icon: ChevronsDown,
      enabled: hasBad,
      run: step(1),
    },
    {
      id: 'run.previousFailure',
      title: () => t('Về request hỏng trước đó'),
      shortcut: 'Shift+F8',
      icon: ChevronsUp,
      enabled: hasBad,
      run: step(-1),
    },
    {
      id: 'run.list',
      title: () => t('Xem các lần chạy collection'),
      icon: History,
      menu: ['view', 311],
      run: () => openTab({ type: LIST, id: LIST }),
    },
    {
      id: 'run.import',
      title: () => t('Mở file kết quả chạy collection…'),
      icon: FileUp,
      run: importRun,
    },
  ],
};
