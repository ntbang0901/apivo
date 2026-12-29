import type { Restored, TrashItem } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { type Destination, placeOf } from '@/features/parts/DestinationFields';
import { attempt, standsAlone } from '@/features/parts/items';
import { workspaceName } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import { goTo } from '@/state/links';
import { useSession } from '@/state/session';
import { confirm, openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { toast, toastError } from '@/ui/toast';
import { RestoreDialog } from './RestoreDialog';

/**
 * Restores to the original place. If that is gone, ask for another, since deleted things must not be stuck
 * here.
 */
export async function restore(items: TrashItem[]): Promise<void> {
  const done: Restored[] = [];
  const homeless: TrashItem[] = [];
  let reason = '';
  try {
    for (const item of items) {
      try {
        done.push(await call('trash.restore', { id: item.id }));
      } catch (error) {
        if (!(error instanceof EngineError) || error.code !== 'refused') throw error;
        homeless.push(item);
        reason = errorMessage(error);
      }
    }
  } catch (error) {
    toastError(t("Couldn't restore it"), error);
  }
  announce(items, done);
  for (const isRoot of [true, false]) {
    const group = homeless.filter(({ kind }) => standsAlone(kind) === isRoot);
    if (group.length) await restoreElsewhere(group, reason);
  }
}

export async function restoreElsewhere(items: TrashItem[], reason?: string): Promise<void> {
  await openDialog((close) => <RestoreDialog items={items} reason={reason} close={close} />);
}

export async function restoreTo(items: TrashItem[], destination: Destination): Promise<boolean> {
  const { path } = destination;
  if (!path) return false;
  let place = placeOf(destination);
  const done: Restored[] = [];
  const isDone = await attempt(t("Couldn't restore it"), async () => {
    for (const { id } of items) {
      const restored = await call('trash.restore', { id, workspace: path, place: {}, ...place });
      done.push(restored);
      // The new collection is created once; later things join the first.
      if (restored.parent) place = { place: { parent: restored.parent } };
    }
    return true;
  });
  announce(items, done);
  // After a partial restore the rest is still in the trash, and this picker is no longer right.
  return isDone !== null || done.length > 0;
}

function announce(items: TrashItem[], done: Restored[]): void {
  const [first] = done;
  if (!first) return;
  const target = workspaceName(first.workspace);
  const isAway = first.workspace !== useSession.getState().workspace?.id;
  const name = items.length === 1 ? items[0]?.name : undefined;
  const left = done.flatMap((one) => one.left);
  toast(titleOf({ name, count: done.length, target: isAway ? target : '' }), {
    kind: 'ok',
    description: left.length
      ? t("Secret values didn't come along. Enter them again: {names}.", { names: left.join(', ') })
      : undefined,
    action: {
      label: t('Open'),
      run: () => void goTo({ workspace: first.workspace, item: first.id, example: null }),
    },
  });
}

function titleOf({ name, count, target }: { name?: string; count: number; target: string }) {
  if (name === undefined) {
    return target
      ? t('Restored {count} {count:item|items} to “{target}”', { count, target })
      : t('Restored {count} {count:item|items}', { count });
  }
  return target
    ? t('Restored “{name}” to “{target}”', { name, target })
    : t('Restored “{name}”', { name });
}

/** The only thing here that cannot be undone, so it always asks. */
export async function purge(items: TrashItem[]): Promise<void> {
  const [first] = items;
  if (!first) return;
  const count = items.length;
  const inside = items.reduce((sum, item) => sum + item.inside, 0);
  const isAgreed = await confirm({
    title:
      count === 1
        ? t('Delete “{name}” forever?', { name: namedOr(first.name) })
        : t('Delete {count} {count:item|items} forever?', { count }),
    message: inside
      ? t("The {count} {count:item|items} inside {count:goes|go} too. This can't be undone.", {
          count: inside,
        })
      : t("This can't be undone."),
    confirmLabel: t('Delete forever'),
    danger: true,
  });
  if (!isAgreed) return;
  await attempt(t("Couldn't delete it"), async () => {
    await call('trash.purge', { ids: items.map(({ id }) => id) });
    toast(t('Deleted {count} {count:item|items} forever', { count }), { kind: 'ok' });
  });
}
