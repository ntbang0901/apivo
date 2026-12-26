import type { SourceShape } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { allTabs, useTabs } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { dropRuns, runQuery } from './run';
import { fillShape, useDatasets } from './state';

/** Đủ để biết file đã đổi: khác một trong những thứ này là kết quả trên màn hình đã cũ. */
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

/** Chạy lại những câu đang có kết quả trên màn hình của một dataset. */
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
};

onEngine('dataFilesChanged', look);
// File nằm ngoài workspace thì không ai báo, nên quay lại app là nhìn lại.
window.addEventListener('focus', look);
useTabs.subscribe(({ model }, before) => {
  if (model !== before.model) dropRuns(openDatasets());
});
