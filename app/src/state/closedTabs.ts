import { docOf } from './docs';
import { EXAMPLE, ownerOf } from './examples';
import { recall, remember, useMemory } from './memory';
import type { TabData } from './tabs';
import { nodeOf } from './tree';

const KEY = 'closed tabs';
const KEPT = 30;
const NONE: TabData[] = [];

const same = (a: TabData, b: TabData) => a.type === b.type && a.id === b.id;

/** What was in the tab can still be opened. */
export const isAlive = ({ type, id }: TabData): boolean => {
  if (type === EXAMPLE) return ownerOf(id) !== null;
  return type !== 'item' || Boolean(nodeOf(id) || docOf(id));
};

export function rememberClosed({ preview: _, ...tab }: TabData): void {
  const list = [tab, ...recall(KEY, NONE).filter((other) => !same(other, tab))];
  remember(KEY, list.slice(0, KEPT));
}

export function forgetClosed(tab: TabData): void {
  remember(
    KEY,
    recall(KEY, NONE).filter((other) => !same(other, tab)),
  );
}

export const lastClosed = (): TabData | undefined => recall(KEY, NONE).find(isAlive);

/** Recently closed tabs, newest first. */
export const useClosedTabs = (): TabData[] => useMemory(KEY, NONE)[0].filter(isAlive);
