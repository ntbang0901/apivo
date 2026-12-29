/**
 * Which tabs stay in the page while hidden. Light tabs stay so switching is instant, tabs with a large body
 * not looked at for long are removed; response and editor panes remember their reading place.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { TabNode } from 'react-resizable-panels';
import { useDocs } from '@/state/docs';
import { reportKey, useSends } from '@/state/send';
import { useSlack } from '@/state/slack';
import { allTabs, type TabData, tabKey, tabsets, useTabs } from '@/state/tabs';

const MOST = 12;
/** What stays while idle. Rebuilding a small tab is only a frame or two slower. */
const IDLE_MOST = 4;
/** Body sizes are in bytes. Above this, one tab counts for more than a dozen small ones. */
const HEAVY = 1024 * 1024;
/** All hidden heavy tabs together stay under this. */
const BUDGET = 24 * 1024 * 1024;
/**
 * A heavy tab hidden for longer than this many milliseconds is removed. Rebuilding it takes a few hundred
 * milliseconds.
 */
export const LINGER = 2 * 60_000;

interface Tabs {
  /** The most recently viewed tab is first. */
  recent: string[];
  /** Tabs that are in the page. */
  mounted: ReadonlySet<string>;
  /** The tab shown in each group. */
  visible: ReadonlySet<string>;
  weigh: (key: string) => number;
  /** Milliseconds since the tab stopped being shown. */
  awayFor: (key: string) => number;
  /** Removing this tab loses nothing the user typed. */
  canRest: (key: string) => boolean;
  idle: boolean;
}

export function keptTabs(tabs: Tabs): string[] {
  const { recent, mounted, visible, weigh, awayFor, canRest, idle } = tabs;
  const kept: string[] = [];
  let heavy = 0;
  for (const [at, key] of recent.entries()) {
    const isShown = visible.has(key);
    // A tab never drawn is not drawn ahead while hidden.
    if (!isShown && !mounted.has(key)) continue;
    const weight = weigh(key);
    const isHeavy = weight > HEAVY;
    // Going back and forth between two tabs must be instant, however heavy they are.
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

/** When each tab stopped being shown, and a tick that redraws once a tab has been hidden long enough. */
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
  // A new response makes the tab heavier, so it is weighed again.
  useSends((state) => state.reports);
  const mounted = useRef<ReadonlySet<string>>(new Set());
  const tabs = new Map(allTabs(model).map((tab) => [tabKey(tab), tab]));
  const visible = new Set(
    tabsets(model.root).flatMap((set) => set.selectedId ?? set.tabs[0]?.id ?? []),
  );
  const awayFor = useAway(visible);
  const weigh = (key: string) => weighTab(tabs.get(key));
  // Everything typed in a request tab lives in its document; other kinds of tab may hold their own.
  const canRest = (key: string) => {
    const id = tabs.get(key)?.id ?? '';
    return useDocs.getState().docs[id]?.doc.kind === 'request';
  };
  const shape = { recent, mounted: mounted.current, visible, weigh, awayFor, canRest, idle };
  const kept = new Set(keptTabs(shape));
  mounted.current = kept;
  const names = [...kept].join('\n');
  // The tab panel asks again only when this function changes.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `names` stands for `kept`
  return useCallback(
    ({ id }: TabNode<TabData>) => (kept.has(id) ? ('keep-mounted' as const) : ('unmount' as const)),
    [names],
  );
}
