import { create } from 'zustand';
import type { ScratchContents } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { isAlive } from './closedTabs';
import { EXAMPLE } from './examples';
import { writeNow } from './later';
import { openWorkspace, useSession } from './session';
import {
  allTabs,
  openExample,
  openItem,
  openTab,
  type TabData,
  useTabs,
  whenTabsReady,
} from './tabs';
import { nodeOf } from './tree';
import { activeEnvironment, chooseEnvironment } from './variables';

/** Những gì đang nằm trong khu nháp. `null` khi chưa hỏi. */
export const useScratch = create<{ contents: ScratchContents | null }>(() => ({ contents: null }));

export async function loadScratch(): Promise<void> {
  // Request vừa gõ còn đợi ghi nháp thì đếm thiếu.
  await writeNow();
  useScratch.setState({ contents: await call('workspace.scratchContents') });
}

/** Ví dụ "3 request, 1 môi trường, 12 lần gửi". */
export function describeScratch(contents: ScratchContents): string {
  const { collections, requests, environments, sends } = contents;
  const parts = [
    requests && t('{count} request', { count: requests }),
    environments && t('{count} môi trường', { count: environments }),
    sends && t('{count} lần gửi', { count: sends }),
  ].filter(Boolean);
  if (parts.length) return parts.join(', ');
  return collections ? t('{count} collection', { count: collections }) : t('biến toàn cục');
}

/** Tab và môi trường đang chọn, để bày lại ở workspace mà khu nháp vừa chuyển sang. */
export interface Carried {
  tabs: TabData[];
  active: TabData | null;
  environment: string | null;
}

export const carried = (): Carried => ({
  tabs: allTabs().filter(({ type }) => type === 'item' || type === EXAMPLE),
  active: useTabs.getState().active,
  environment: activeEnvironment(),
});

/** Mở lại những gì đã sang theo, bỏ qua thứ còn ở lại khu nháp. Trả về những tab đã mở. */
export async function bringBack({ tabs, active, environment }: Carried): Promise<TabData[]> {
  await whenTabsReady();
  const alive = tabs.filter(isAlive);
  for (const { type, id } of alive) {
    if (type === EXAMPLE) openExample(id);
    else openItem(id);
  }
  if (active && isAlive(active)) openTab(active);
  if (environment && nodeOf(environment)) chooseEnvironment(environment);
  return alive;
}

/** Biến khu nháp thành workspace ở `path` rồi mở nó. */
export async function adoptScratch(path: string, name: string): Promise<void> {
  const here = useSession.getState().workspace?.scratch ? carried() : null;
  // Chữ đang gõ phải vào nháp trước khi nháp được mang đi.
  await writeNow();
  const made = await call('workspace.adopt', { path, name });
  await openWorkspace(made.path);
  if (here) await bringBack(here);
}
