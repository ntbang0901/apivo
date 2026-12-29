import type { SourceShape } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { allTabs, useTabs } from '@/state/tabs';
import { nodeOf, useTree } from '@/state/tree';
import { dropRuns, runQuery } from './run';
import { fillShape, useDatasets } from './state';

/** Enough to know a file changed: if any of these differs the results on screen are stale. */
const mark = (shapes: SourceShape[]) =>
  JSON.stringify(shapes.map((one) => [one.id, one.status, one.size, one.loadedAt, one.rows]));

export async function readShape(id: string): Promise<void> {
  const isHere = whileHere();
  const open = docOf(id)?.doc;
  const doc = open?.kind === 'dataset' ? { doc: open } : {};
  const before = useDatasets.getState().shapes[id];
  const shape = await call('dataset.shape', { id, ...doc }).catch(() => null);
  if (!shape || !isHere()) return;
  fillShape(id, shape);
  if (before && mark(Object.values(before)) !== mark(shape.sources)) rerun(id);
}

/** Watches every dataset's files, so an unopened dataset is also marked when a file is missing. */
export async function readBroken(): Promise<void> {
  const isHere = whileHere();
  const found = await call('dataset.broken').catch(() => null);
  if (!found || !isHere()) return;
  useDatasets.setState({ lost: Object.fromEntries(found.map((one) => [one.id, one.message])) });
}

/** Reruns a dataset's queries whose results are on screen. */
function rerun(id: string): void {
  for (const [key, run] of Object.entries(useDatasets.getState().runs)) {
    if (key.startsWith(`${id}/`)) void runQuery(id, key, run.what, run.params, run.read);
  }
}

const openDatasets = (): Set<string> =>
  new Set(
    allTabs()
      .filter(({ type, id }) => type === 'item' && nodeOf(id)?.kind === 'dataset')
      .map(({ id }) => id),
  );

const look = () => {
  for (const id of openDatasets()) void readShape(id);
  if (useTree.getState().datasets.length) void readBroken();
};

onEngine('dataFilesChanged', look);
// Nobody reports changes to files outside the workspace, so returning to the app looks again.
window.addEventListener('focus', look);
useTabs.subscribe(({ model }, before) => {
  if (model !== before.model) dropRuns(openDatasets());
});
