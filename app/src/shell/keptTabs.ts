/**
 * Tab nào còn nằm trong trang khi đang khuất. Tab nhẹ giữ lại để đổi tab là có ngay, tab có body lớn mà
 * lâu không xem thì gỡ; khung response và khung soạn tự nhớ chỗ đang đọc.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { TabNode } from 'react-resizable-panels';
import { useDocs } from '@/state/docs';
import { reportKey, useSends } from '@/state/send';
import { useSlack } from '@/state/slack';
import { allTabs, type TabData, tabKey, tabsets, useTabs } from '@/state/tabs';

const MOST = 12;
/** Lúc rảnh còn chừng này. Dựng lại một tab nhỏ chỉ chậm hơn một hai khung hình. */
const IDLE_MOST = 4;
/** Cỡ body tính bằng byte. Nặng hơn mức này thì một tab đáng kể hơn cả chục tab nhỏ. */
const HEAVY = 1024 * 1024;
/** Mọi tab nặng đang khuất cộng lại không quá mức này. */
const BUDGET = 24 * 1024 * 1024;
/** Tab nặng khuất lâu hơn chừng này mili giây thì gỡ. Dựng lại nó mất vài trăm mili giây. */
export const LINGER = 2 * 60_000;

interface Tabs {
  /** Tab vừa xem đứng đầu. */
  recent: string[];
  /** Tab đang nằm trong trang. */
  mounted: ReadonlySet<string>;
  /** Tab đang hiện ở từng khung. */
  visible: ReadonlySet<string>;
  weigh: (key: string) => number;
  /** Số mili giây từ lúc tab thôi hiện. */
  awayFor: (key: string) => number;
  /** Gỡ tab này không làm mất gì người dùng đang nhập. */
  canRest: (key: string) => boolean;
  idle: boolean;
}

export function keptTabs(tabs: Tabs): string[] {
  const { recent, mounted, visible, weigh, awayFor, canRest, idle } = tabs;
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
    const isStale = idle || awayFor(key) >= LINGER || heavy + weight > BUDGET;
    const most = idle && canRest(key) ? IDLE_MOST : MOST;
    if (!isNeeded && (kept.length >= most || (isHeavy && isStale))) continue;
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

/** Lúc từng tab thôi hiện, và nhịp vẽ lại khi có tab khuất đủ lâu. */
function useAway(visible: ReadonlySet<string>): (key: string) => number {
  const shown = useRef<ReadonlySet<string>>(visible);
  const left = useRef(new Map<string, number>());
  const now = Date.now();
  for (const key of shown.current) if (!visible.has(key)) left.current.set(key, now);
  for (const key of visible) left.current.delete(key);
  shown.current = visible;
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => tick((old) => old + 1), LINGER / 4);
    return () => clearInterval(timer);
  }, []);
  return (key) => now - (left.current.get(key) ?? now);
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
  const awayFor = useAway(visible);
  const weigh = (key: string) => weighTab(tabs.get(key));
  // Mọi thứ người dùng nhập ở tab request nằm trong tài liệu; tab loại khác có thể đang giữ riêng.
  const canRest = (key: string) => {
    const id = tabs.get(key)?.id ?? '';
    return useDocs.getState().docs[id]?.doc.kind === 'request';
  };
  const shape = { recent, mounted: mounted.current, visible, weigh, awayFor, canRest, idle };
  const kept = new Set(keptTabs(shape));
  mounted.current = kept;
  const names = [...kept].join('\n');
  // Khung tab chỉ hỏi lại khi hàm này đổi.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `names` đại diện cho `kept`
  return useCallback(
    ({ id }: TabNode<TabData>) => (kept.has(id) ? ('keep-mounted' as const) : ('unmount' as const)),
    [names],
  );
}
