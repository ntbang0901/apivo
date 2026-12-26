import { docOf } from './docs';
import { recall, remember, useMemory } from './memory';
import type { TabData } from './tabs';
import { nodeOf } from './tree';

const KEY = 'closed tabs';
const KEPT = 30;
const NONE: TabData[] = [];

const same = (a: TabData, b: TabData) => a.type === b.type && a.id === b.id;

/** Thứ nằm trong tab vẫn còn mở được. */
export const isAlive = ({ type, id }: TabData) =>
  type !== 'item' || Boolean(nodeOf(id) || docOf(id));

/** Danh sách này là đường duy nhất để quay lại chữ chưa lưu của một tab đã đóng. */
const hasDraft = ({ type, id }: TabData) => type === 'item' && docOf(id) !== undefined;

export function rememberClosed({ preview: _, ...tab }: TabData): void {
  const list = [tab, ...recall(KEY, NONE).filter((other) => !same(other, tab))];
  remember(
    KEY,
    list.filter((one, index) => index < KEPT || hasDraft(one)),
  );
}

export function forgetClosed(tab: TabData): void {
  remember(
    KEY,
    recall(KEY, NONE).filter((other) => !same(other, tab)),
  );
}

export const lastClosed = (): TabData | undefined => recall(KEY, NONE).find(isAlive);

/** Các tab vừa đóng, mới nhất đứng đầu. */
export const useClosedTabs = (): TabData[] => useMemory(KEY, NONE)[0].filter(isAlive);
