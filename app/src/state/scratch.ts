import { create } from 'zustand';
import type { ScratchContents } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { isAlive } from './closedTabs';
import { EXAMPLE } from './examples';
import { writeNow } from './later';
import { recallAll, restoreAll } from './memory';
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

/** Ví dụ "3 request, 1 môi trường, 2 dataset, 1 mẫu header, 12 lần gửi". */
export function describeScratch(contents: ScratchContents): string {
  const { collections, requests, mocks, environments, datasets, headerPresets, sends } = contents;
  const parts = [
    requests && t('{count} {count:request|requests}', { count: requests }),
    mocks && t('{count} {count:mock|mocks}', { count: mocks }),
    environments && t('{count} {count:environment|environments}', { count: environments }),
    datasets && t('{count} {count:dataset|datasets}', { count: datasets }),
    headerPresets && t('{count} {count:header preset|header presets}', { count: headerPresets }),
    sends && t('{count} {count:send|sends}', { count: sends }),
  ].filter(Boolean);
  if (parts.length) return parts.join(', ');
  return collections
    ? t('{count} {count:collection|collections}', { count: collections })
    : t('globals');
}

/** Tab, môi trường đang chọn và chữ gõ dở, để bày lại ở workspace mà khu nháp vừa chuyển sang. */
export interface Carried {
  tabs: TabData[];
  active: TabData | null;
  environment: string | null;
  /** Câu SQL và YAML chưa lưu nằm trong bộ nhớ giao diện, không nằm trong nháp. */
  notes: Record<string, unknown>;
}

const isDataset = (id: string | undefined) => id !== undefined && nodeOf(id)?.kind === 'dataset';

/** Khóa của thứ được nhớ cho riêng một phần tử tận cùng bằng ID của nó. */
const notesOfDatasets = () => recallAll('workspace', (key) => isDataset(key.split(' ').at(-1)));

export const carried = (): Carried => ({
  tabs: allTabs().filter(({ type, id }) => type === 'item' || type === EXAMPLE || isDataset(id)),
  active: useTabs.getState().active,
  environment: activeEnvironment(),
  notes: notesOfDatasets(),
});

/**
 * Mở lại những gì đã sang theo, bỏ qua thứ còn ở lại khu nháp. Trả về những gì đã bày ra. Chỗ này đã
 * nhớ sẵn điều gì cho cùng phần tử thì giữ, trừ khi `isLatest`.
 */
export async function bringBack(
  { tabs, active, environment, notes }: Carried,
  isLatest = false,
): Promise<Pick<Carried, 'tabs' | 'notes'>> {
  await whenTabsReady();
  const here = notesOfDatasets();
  const coming = Object.entries(notes).filter(
    ([key]) => isDataset(key.split(' ').at(-1)) && (isLatest || here[key] == null),
  );
  const brought = Object.fromEntries(coming);
  // Trước khi mở tab, vì tab YAML đọc chữ gõ dở ngay lúc hiện ra.
  restoreAll('workspace', brought);
  const isHere = (tab: TabData) =>
    isAlive(tab) && (tab.type === 'item' || tab.type === EXAMPLE || isDataset(tab.id));
  const alive = tabs.filter(isHere);
  for (const tab of alive) {
    if (tab.type === EXAMPLE) openExample(tab.id);
    else if (tab.type === 'item') openItem(tab.id);
    else openTab(tab);
  }
  // Tab không gắn với phần tử nào, như Cài đặt, thì ở đâu cũng mở được.
  const isCarried = tabs.some(({ type, id }) => type === active?.type && id === active.id);
  if (active && (isCarried ? isHere(active) : isAlive(active))) openTab(active);
  if (environment && nodeOf(environment)) chooseEnvironment(environment);
  return { tabs: alive, notes: brought };
}

/**
 * Biến khu nháp thành workspace ở `path` rồi mở nó. `false` khi đã chuyển xong mà chưa mở được, hoặc người
 * dùng thôi không đợi.
 */
export async function adoptScratch(path: string, name: string): Promise<boolean> {
  const here = useSession.getState().workspace?.scratch ? carried() : null;
  // Chữ đang gõ phải vào nháp trước khi nháp được mang đi.
  await writeNow();
  const made = await call('workspace.adopt', { path, name });
  if (!(await openWorkspace(made.path))) return false;
  if (here) await bringBack(here);
  return true;
}
