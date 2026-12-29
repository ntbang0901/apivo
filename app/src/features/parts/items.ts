import type { Doc, Kind, LeftVariables, Spot } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { editedDocs, renameItem } from '@/state/docs';
import { nameOf, nodeOf, outermost, pathTo, whenTree } from '@/state/tree';
import { toastError } from '@/ui/toast';
import { askBeforeLeaving } from './LeaveDialog';
import { variableNames } from './leftBehind';
import { undoable } from './undo';

export { outermost };

/** Does something and reports at the corner of the screen if it fails. */
export async function attempt<T>(problem: string, work: () => Promise<T>): Promise<T | null> {
  try {
    return await work();
  } catch (error) {
    toastError(problem, error);
    return null;
  }
}

export async function createItem(doc: Doc, place: Spot): Promise<string | null> {
  const created = await attempt(t("Couldn't create it"), () => call('item.create', { doc, place }));
  if (!created) return null;
  await whenTree(() => Boolean(nodeOf(created.id)));
  return created.id;
}

export async function rename(id: string, name: string): Promise<void> {
  await attempt(t("Couldn't rename it"), () => renameItem(id, name));
}

export async function duplicateItems(ids: string[]): Promise<string[]> {
  const copies: string[] = [];
  const secrets: LeftVariables[] = [];
  await attempt(t("Couldn't duplicate it"), async () => {
    for (const id of outermost(ids)) {
      const copy = await call('item.duplicate', { id, drafts: editedDocs() });
      copies.push(copy.id);
      secrets.push(...copy.secrets);
    }
  });
  if (!copies.length) return copies;
  await whenTree(() => copies.every(nodeOf));
  const names = variableNames(secrets);
  undoable(
    t('Duplicated {count} {count:item|items}', { count: copies.length }),
    () => attempt(t("Couldn't undo"), () => call('item.remove', { ids: copies })),
    names
      ? {
          description: t(
            "Secret values don't come along with the copy. Enter them again: {names}.",
            { names },
          ),
        }
      : { quiet: true },
  );
  return copies;
}

/** A kind at the top level of the workspace, inside no item. */
export const standsAlone = (kind: Kind | undefined): boolean =>
  kind === 'collection' || kind === 'environment' || kind === 'dataset' || kind === 'mock';

export const nodeName = (id: string | null | undefined): string => {
  const node = nodeOf(id);
  return node ? nameOf(node) : '';
};

/** The name of one item, or the count when there are several. */
export const describeItems = (ids: string[]): { name: string; count: number } => ({
  name: nodeName(ids[0]),
  count: ids.length,
});

/** The message when an original disappears and its copies become independent requests. */
const detachedNote = (count: number): string | undefined =>
  count
    ? t(
        '{count} {count:request that followed the deleted original is|requests that followed the deleted original are} now separate, with all content intact.',
        { count },
      )
    : undefined;

/** Deleting moves to the trash, so no confirmation but an undo. */
export async function removeItems(ids: string[]): Promise<boolean> {
  const items = outermost(ids);
  if (!items.length) return false;
  const { name, count } = describeItems(items);
  const removed = await attempt(t("Couldn't delete it"), () => call('item.remove', { ids: items }));
  if (!removed) return false;
  undoable(
    count === 1
      ? t('Moved “{name}” to the trash', { name })
      : t('Moved {count} {count:item|items} to the trash', { count }),
    () => restore(removed.trash),
    { description: detachedNote(removed.detached) },
  );
  return true;
}

async function restore(trash: string[]): Promise<void> {
  await attempt(t("Couldn't restore it"), async () => {
    // Each item's position was recorded after those deleted before it were gone, so restore in reverse.
    for (const id of trash.toReversed()) await call('trash.restore', { id });
  });
}

export async function moveItems(ids: string[], place: Spot, title?: string): Promise<boolean> {
  const items = outermost(ids);
  if (!items.length) return false;
  // Only reordering shows its result right under the pointer, so nothing more to report.
  const quiet = !title && items.every((id) => nodeOf(id)?.parent === (place.parent ?? null));
  const { name, count } = describeItems(items);
  const target = nodeName(place.parent);
  const isHere = whileHere();
  const variables = await variablesLeft(items, place.parent);
  if (!variables) return false;
  let bring: boolean | undefined = false;
  if (variables.left.length) {
    bring = await askBeforeLeaving({
      title:
        count === 1
          ? t('Move “{name}” to “{target}”', { name, target })
          : t('Move {count} {count:item|items} to “{target}”', { count, target }),
      left: variables.left,
      target: variables.collection,
    });
    if (bring === undefined) return false;
  }
  // Another workspace can have an item with the same ID.
  if (!isHere()) return false;
  const moved = await attempt(t("Couldn't move"), () =>
    call('item.move', { ids: items, place, ...(bring ? { bring } : {}) }),
  );
  if (!moved) return false;
  await whenTree(() => items.every((id) => nodeOf(id)?.parent === (place.parent ?? null)));
  const { undo, brought } = moved;
  const back = async () => {
    await attempt(t("Couldn't undo"), () =>
      call('item.putBack', { places: undo, ...(brought ? { brought } : {}) }),
    );
  };
  const words =
    count === 1
      ? t('Moved “{name}” to “{target}”', { name, target })
      : t('Moved {count} {count:item|items} to “{target}”', { count, target });
  const description =
    variables.left.length && !bring
      ? t('Variables not copied: {names}.', { names: variableNames(variables.left) })
      : undefined;
  undoable(title ?? words, back, { quiet, description });
  return true;
}

/**
 * Variables that will be lost when an item moves to another collection. `null` when the engine cannot be
 * asked.
 */
async function variablesLeft(
  ids: string[],
  parent: string | undefined,
): Promise<{ collection: string; left: LeftVariables[] } | null> {
  const home = (id: string) => pathTo(id)[0];
  const collection = parent ? home(parent) : undefined;
  if (!parent || !collection || ids.every((id) => home(id)?.id === collection.id)) {
    return { collection: '', left: [] };
  }
  const needs = await attempt(t("Couldn't move"), () => call('item.needs', { ids, into: parent }));
  return needs && { collection: nameOf(collection), left: needs.variables };
}

export async function revealFile(id: string): Promise<void> {
  await attempt(t("Couldn't open the folder"), async () => {
    const { path } = await call('item.read', { id });
    await platform.reveal(path);
  });
}
