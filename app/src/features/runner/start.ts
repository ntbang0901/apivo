import type { RunConfig, RunPick, RunRow } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { passGates } from '@/state/gates';
import { openTab } from '@/state/tabs';
import { nodeOf, outermost, pathTo } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { aimAt, resultList } from './aim';
import type { Loaded } from './runs';
import { changeTab, openSetup, stateOf, TYPE, wayOf } from './tab';

interface Start {
  targets: string[];
  config: RunConfig;
  /** Only these places. Missing means run everything. */
  only?: RunPick[];
  /** Missing means follow `config`, `null` means use none. */
  environment?: string | null;
}

/** The environment actually used, `null` for none. */
export const environmentOf = ({ environment }: RunConfig): string | null =>
  environment === null ? activeEnvironment() : environment || null;

let starting: Promise<unknown> = Promise.resolve();

/** A very short run can report done before the tab knows it is showing it. */
export const whenStarted = (): Promise<unknown> => starting;

/** Tabs just told to run that the engine has not answered. */
const waiting = new Set<string>();

/** Runs in this tab. Results show right there. */
export async function startRun(tab: string, start: Start): Promise<void> {
  if (waiting.has(tab)) return;
  waiting.add(tab);
  await begin(tab, start).finally(() => waiting.delete(tab));
}

async function begin(tab: string, { targets, config, only, ...rest }: Start): Promise<void> {
  const above = targets.flatMap((id) => pathTo(id).map((node) => node.id));
  const { environment = environmentOf(config) } = rest;
  const isSaved = await saveFirst(
    outermost(targets),
    t('Collection runs use what is saved in the files.'),
    [...above, ...[environment, config.rows?.dataset].flatMap((id) => id || [])],
  );
  if (!isSaved) return;
  const params = {
    targets,
    config,
    ...(environment ? { environment } : {}),
    ...(only ? { only } : {}),
  };
  const isHere = whileHere();
  const work = attempt(t("Couldn't start the run"), async () => {
    const passed = await passGates({ run: params });
    // The user may have changed their mind or switched workspaces while being asked.
    return passed && isHere() ? call('run.start', { ...params, ...passed }) : null;
  });
  starting = work.then((entry) => {
    if (!entry) return;
    changeTab(tab, { shown: entry.id, view: 'result' });
    aimAt(resultList(entry.id));
  });
  await starting;
}

/** Runs what is selected in the tab. */
export async function runTab(tab: string): Promise<void> {
  const state = stateOf(tab);
  const { targets, config } = state;
  await wayOf(state)?.run(tab, { targets, config });
}

/** Skips the configuration step and uses exactly what was chosen last time. */
export function runNow(targets: string[]): Promise<void> {
  const tab = openSetup(outermost(targets));
  return runTab(tab);
}

export async function stopRun(run: number): Promise<void> {
  await attempt(t("Couldn't stop the run"), () => call('run.stop', { run }));
}

/**
 * Reruns a run with its own settings and environment, even if the tab's configuration or the app's
 * environment changed. `rows` are the rows to rerun, missing means all.
 */
export async function runAgain(tab: string, { entry, setup, items }: Loaded, rows?: RunRow[]) {
  const picks = rows?.flatMap(({ item, iteration }) => {
    const id = items[item]?.id;
    return id ? [{ item: id, iteration }] : [];
  });
  const only = picks ?? (setup.only.length ? setup.only : undefined);
  await startRun(tab, {
    targets: entry.targets,
    config: setup.config,
    environment: entry.environment,
    ...(only ? { only } : {}),
  });
  openTab({ type: TYPE, id: tab });
}

/** An imported file does not say where a request is in the workspace, and what once ran may be deleted. */
export const canRunAgain = ({ entry, items }: Loaded): boolean =>
  entry.targets.some((id) => nodeOf(id)) && items.some(({ id }) => id !== null);
