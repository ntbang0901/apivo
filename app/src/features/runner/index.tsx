import {
  ChevronsDown,
  ChevronsUp,
  CircleHelp,
  FileUp,
  History,
  Play,
  RotateCw,
  Square,
  Zap,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { type Feature, findCommand, isUsable, runCommand } from '@/shell/registry';
import { isInTree, pickedItems } from '@/state/picked';
import { openTab, useTabs } from '@/state/tabs';
import { isGroup, nodeOf, outermost, useTree } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { aimAt, HISTORY } from './aim';
import { resultDrop } from './drop';
import { english } from './english';
import { importRun } from './files';
import { RunList } from './history/RunList';
import { leaveRuns } from './leaving';
import './notify';
import { RunStatus } from './RunStatus';
import { RunLabel, RunTab, runName } from './RunTab';
import { RunButton } from './RunTools';
import { goToBad } from './result/look';
import { type Loaded, useRuns } from './runs';
import { Options } from './setup/Options';
import { canRunAgain, runAgain, runNow, runTab, startRun, stopRun } from './start';
import { changeTab, LIST, openSetup, stateOf, TYPE, tabFor } from './tab';
import { answerWaiting, isWaiting } from './waiting';

/** Tab chạy đang mở và kết quả đang hiện trong đó. */
function activeRun(): { tab: string; run: Loaded | null } | null {
  const { active } = useTabs.getState();
  if (active?.type !== TYPE) return null;
  const { shown, view } = stateOf(active.id);
  return { tab: active.id, run: view === 'result' ? (runOf(shown) ?? null) : null };
}

const runOf = (id: number | null) => useRuns.getState().opened[id ?? -1];

const canRun = (node: TreeNode | undefined): node is TreeNode =>
  node?.kind === 'request' || isGroup(node?.kind);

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
  // Chọn lẫn cả loại chưa chạy được thì vẫn chạy; khung chạy nói đã bỏ qua mấy mục.
  if (!nodes.some(canRun) || nodes.some(({ kind }) => kind === 'environment')) return [];
  const ids = outermost(nodes.map(({ id }) => id));
  return [
    { label: t('Chạy…'), icon: Play, onSelect: () => openSetup(ids) },
    { label: t('Chạy ngay'), icon: Zap, onSelect: () => void runNow(ids) },
  ];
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
      order: 22,
      component: RunStatus,
    },
  ],
  tools: [
    {
      id: 'run',
      order: 30,
      title: () => t('Chạy cả collection'),
      icon: Play,
      command: 'run.open',
      note: () => {
        const command = findCommand('run.open');
        return command && !isUsable(command) ? t('chọn trong cây trước') : undefined;
      },
      run: () => runCommand('run.open'),
    },
  ],
  sidebar: [
    {
      id: 'runs',
      title: () => t('Các lần chạy'),
      icon: History,
      order: 50,
      place: 'section',
      run: () => runCommand('run.list'),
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
  fileDrops: [resultDrop],
  commands: [
    {
      id: 'run.open',
      title: () => t('Chạy collection'),
      shortcut: 'Mod+Shift+R',
      once: true,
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
      once: true,
      icon: Zap,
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
      once: true,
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
      id: 'run.answer',
      title: () => t('Trả lời lần chạy đang chờ'),
      icon: CircleHelp,
      enabled: isWaiting,
      run: answerWaiting,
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
      run: () => {
        openTab({ type: LIST, id: LIST });
        aimAt(HISTORY);
      },
    },
    {
      id: 'run.import',
      title: () => t('Mở file kết quả chạy collection…'),
      icon: FileUp,
      run: importRun,
    },
  ],
};
