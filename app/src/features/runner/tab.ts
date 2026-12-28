import { useMemo } from 'react';
import type { RunConfig, RunEntry } from '@/engine/api';
import { contributions, type RunWay } from '@/shell/registry';
import { onEngine } from '@/state/events';
import { recall, recallAll, remember, useMemory } from '@/state/memory';
import { allTabs, goToTab, openTab, type TabData, tabKey, useTabs } from '@/state/tabs';
import { nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { aimAt, resultList, setupList } from './aim';
import { blankConfig } from './config';
import { closeRun, useRuns } from './runs';

export const TYPE = 'run';
/** Tab danh sách các lần chạy. */
export const LIST = 'runs';
const RESULT = 'result:';

/** Tab chạy nhớ những gì. Cấu hình và kết quả nằm chung một tab. */
export interface RunState {
  targets: string[];
  config: RunConfig;
  /** Lần chạy đang xem kết quả. */
  shown: number | null;
  view: 'setup' | 'result';
  /** Cách chạy đang chọn. Trống là cách đầu tiên. */
  way?: string;
}

/** Lần chạy mà tab này được mở ra để xem, khi nó mở từ lịch sử. */
export function resultOf(id: string): number | null {
  return id.startsWith(RESULT) ? Number(id.slice(RESULT.length)) : null;
}

const KEY = 'run ';
const keyOf = (id: string) => `${KEY}${id}`;

/** Chọn lại đúng những thứ đó thì vào đúng tab cũ, dù bấm theo thứ tự khác. */
export const tabFor = (targets: string[]) => targets.toSorted().join('+');

function initialOf(id: string): RunState {
  const run = resultOf(id);
  if (run === null) {
    return { targets: id.split('+'), config: blankConfig(), shown: null, view: 'setup' };
  }
  const opened = useRuns.getState().opened[run];
  return {
    targets: opened?.entry.targets ?? [],
    config: opened?.setup.config ?? blankConfig(),
    shown: run,
    view: 'result',
  };
}

export const stateOf = (id: string): RunState =>
  recall<RunState | null>(keyOf(id), null) ?? initialOf(id);

export function changeTab(id: string, change: Partial<RunState>): void {
  remember(keyOf(id), { ...stateOf(id), ...change });
  if ('shown' in change) dropUnseen();
}

/** Kết quả không còn tab nào xem thì thôi giữ trong bộ nhớ, vì một lần chạy có thể có hàng vạn dòng. */
function dropUnseen(): void {
  const tabs = allTabs();
  for (const run of Object.keys(useRuns.getState().opened).map(Number)) {
    if (!tabs.some((tab) => isShowing(tab, run))) closeRun(run);
  }
}

useTabs.subscribe(({ model }, before) => {
  if (model !== before.model) dropUnseen();
});

export const changeConfig = (id: string, change: Partial<RunConfig>): void =>
  changeTab(id, { config: { ...stateOf(id).config, ...change } });

// The settings of a tab live only here until the user saves them, so the engine can't rename them.
onEngine('scenarioRenamed', ({ mock, from, to }) => {
  const tabs = recallAll('workspace', (key) => key.startsWith(KEY)) as Record<string, RunState>;
  for (const [key, tab] of Object.entries(tabs)) {
    const mocks = tab.config.mocks.map((one) =>
      one.mock === mock && one.scenario === from ? { ...one, scenario: to } : one,
    );
    if (mocks.some((one, at) => one !== tab.config.mocks[at])) {
      remember(key, { ...tab, config: { ...tab.config, mocks } });
    }
  }
});

export function useRunTab(id: string): RunState {
  const [saved] = useMemory<RunState | null>(keyOf(id), null);
  const opened = useRuns((runs) => runs.opened[resultOf(id) ?? -1]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: đọc xong lần chạy thì mới biết cấu hình
  const initial = useMemo(() => initialOf(id), [id, opened?.entry.id]);
  return saved ?? initial;
}

/** Cách đang chọn, hoặc cách đầu tiên khi tính năng góp cách đó không còn. */
export function wayOf({ way }: RunState): RunWay | undefined {
  const ways = contributions('runWays');
  return ways.find(({ id }) => id === way) ?? ways[0];
}

/** Mở tab cấu hình cho những phần tử này. Collection nào đứng trước trong cây thì chạy trước. */
export function openSetup(targets: string[]): string {
  const id = tabFor(targets);
  const { collections } = useTree.getState();
  const place = (target: string) => collections.indexOf(pathTo(target)[0]?.id ?? '');
  const ordered = targets.toSorted((a, b) => place(a) - place(b));
  changeTab(id, { view: 'setup', targets: ordered });
  openTab({ type: TYPE, id });
  aimAt(setupList(id));
  return id;
}

export function openResult(run: number): void {
  openTab({ type: TYPE, id: `${RESULT}${run}` });
  aimAt(resultList(run));
}

/** Tới tab đang hiện lần chạy này, chưa có thì mở. */
export function showRun(run: number): void {
  const tab = allTabs().find((one) => isShowing(one, run));
  if (!tab) {
    openResult(run);
    return;
  }
  changeTab(tab.id, { view: 'result' });
  goToTab(tabKey(tab));
  aimAt(resultList(run));
}

export const isShowing = ({ type, id }: TabData, run: number): boolean =>
  type === TYPE && stateOf(id).shown === run;

/** Tên của tab: tên những thứ được chạy, hoặc tên của lần chạy khi chúng không còn nữa. */
export function nameFor(id: string, entry?: RunEntry): string {
  const [first, second, ...more] = stateOf(id).targets.flatMap((target) => {
    const node = nodeOf(target);
    return node ? [nameOf(node)] : [];
  });
  if (!first) return entry ? namedOr(entry.name) : '';
  const names = second ? `${first}, ${second}` : first;
  return more.length ? `${names} +${more.length}` : names;
}
