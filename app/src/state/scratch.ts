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

/** What is in the scratch area. `null` until asked. */
export const useScratch = create<{ contents: ScratchContents | null }>(() => ({ contents: null }));

export async function loadScratch(): Promise<void> {
  // A request just typed and still waiting to be written as a draft is missed.
  await writeNow();
  useScratch.setState({ contents: await call('workspace.scratchContents') });
}

/** For example "3 requests, 1 environment, 2 datasets, 1 header preset, 12 sends". */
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

/**
 * Tabs, the selected environment and half-typed text, to lay out again in the workspace the scratch area just
 * moved to.
 */
export interface Carried {
  tabs: TabData[];
  active: TabData | null;
  environment: string | null;
  /** Unsaved SQL and YAML live in interface memory, not in drafts. */
  notes: Record<string, unknown>;
}

const isDataset = (id: string | undefined) => id !== undefined && nodeOf(id)?.kind === 'dataset';

/** The key of something remembered for one item ends with its ID. */
const notesOfDatasets = () => recallAll('workspace', (key) => isDataset(key.split(' ').at(-1)));

export const carried = (): Carried => ({
  tabs: allTabs().filter(({ type, id }) => type === 'item' || type === EXAMPLE || isDataset(id)),
  active: useTabs.getState().active,
  environment: activeEnvironment(),
  notes: notesOfDatasets(),
});

/**
 * Reopens what moved over, skipping what stayed in the scratch area. Returns what was laid out. Anything this
 * place already remembers for the same item is kept, unless `isLatest`.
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
  // Before opening tabs, since the YAML tab reads half-typed text as soon as it appears.
  restoreAll('workspace', brought);
  const isHere = (tab: TabData) =>
    isAlive(tab) && (tab.type === 'item' || tab.type === EXAMPLE || isDataset(tab.id));
  const alive = tabs.filter(isHere);
  for (const tab of alive) {
    if (tab.type === EXAMPLE) openExample(tab.id);
    else if (tab.type === 'item') openItem(tab.id);
    else openTab(tab);
  }
  // A tab tied to no item, like Settings, opens anywhere.
  const isCarried = tabs.some(({ type, id }) => type === active?.type && id === active.id);
  if (active && (isCarried ? isHere(active) : isAlive(active))) openTab(active);
  if (environment && nodeOf(environment)) chooseEnvironment(environment);
  return { tabs: alive, notes: brought };
}

/**
 * Turns the scratch area into a workspace at `path` and opens it. `false` when moved but not opened, or the
 * user stopped waiting.
 */
export async function adoptScratch(path: string, name: string): Promise<boolean> {
  const here = useSession.getState().workspace?.scratch ? carried() : null;
  // Text being typed has to reach the draft before the draft is carried away.
  await writeNow();
  const made = await call('workspace.adopt', { path, name });
  if (!(await openWorkspace(made.path))) return false;
  if (here) await bringBack(here);
  return true;
}
