/**
 * Tab nào còn nằm trong trang khi đang khuất. Tab nhẹ giữ lại để đổi tab là có ngay, tab có body lớn mà
 * lâu không xem thì gỡ; khung response và khung soạn tự nhớ chỗ đang đọc.
 */
import { useCallback, useRef } from 'react';
import type { TabNode } from 'react-resizable-panels';
import { useDocs } from '@/state/docs';
import { reportKey, useSends } from '@/state/send';
import { useSlack } from '@/state/slack';
import { allTabs, type TabData, tabKey, tabsets, useTabs } from '@/state/tabs';

const MOST = 12;
/** Cỡ body tính bằng byte. Nặng hơn mức này thì một tab đáng kể hơn cả chục tab nhỏ. */
const HEAVY = 1024 * 1024;
const BUDGET = 6 * 1024 * 1024;

interface Tabs {
  /** Tab vừa xem đứng đầu. */
  recent: string[];
  /** Tab đang nằm trong trang. */
  mounted: ReadonlySet<string>;
  /** Tab đang hiện ở từng khung. */
  visible: ReadonlySet<string>;
  weigh: (key: string) => number;
  idle: boolean;
}

export function keptTabs({ recent, mounted, visible, weigh, idle }: Tabs): string[] {
  const kept: string[] = [];
  let heavy = 0;
  for (const [at, key] of recent.entries()) {
    const isShown = visible.has(key);
    // Chưa vẽ bao giờ thì không vẽ sẵn ở chỗ khuất.
    if (!isShown && !mounted.has(key)) continue;
    const weight = weigh(key);
    const isHeavy = weight > HEAVY;
    // Đi qua đi lại giữa hai tab phải tức thì, dù chúng nặng.
    const isNeeded = isShown || (!idle && at < 2);
    const isTooMuch = kept.length >= MOST || (isHeavy && (idle || heavy + weight > BUDGET));
    if (!isNeeded && isTooMuch) continue;
    if (isHeavy) heavy += weight;
    kept.push(key);
  }
  return kept;
}

function weighTab(tab: TabData | undefined): number {
  if (!tab) return 0;
  const doc = useDocs.getState().docs[tab.id]?.doc;
  const typed = doc?.kind === 'request' ? (doc.body?.text.length ?? 0) : 0;
  return typed + (useSends.getState().reports[reportKey(tab)]?.response?.size ?? 0);
}

export function useKeptTabs() {
  const model = useTabs((state) => state.model);
  const recent = useTabs((state) => state.recent);
  const idle = useSlack((state) => state.idle);
  // Response mới về thì tab nặng lên, phải cân lại.
  useSends((state) => state.reports);
  const mounted = useRef<ReadonlySet<string>>(new Set());
  const tabs = new Map(allTabs(model).map((tab) => [tabKey(tab), tab]));
  const visible = new Set(
    tabsets(model.root).flatMap((set) => set.selectedId ?? set.tabs[0]?.id ?? []),
  );
  const weigh = (key: string) => weighTab(tabs.get(key));
  const kept = new Set(keptTabs({ recent, mounted: mounted.current, visible, weigh, idle }));
  mounted.current = kept;
  const names = [...kept].join('\n');
  // Khung tab chỉ hỏi lại khi hàm này đổi.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `names` đại diện cho `kept`
  return useCallback(
    ({ id }: TabNode<TabData>) => (kept.has(id) ? ('keep-mounted' as const) : ('unmount' as const)),
    [names],
  );
}
