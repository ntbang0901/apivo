import type { ScanMoved, ScanSpotRef } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { changeTogether } from '@/state/docs';
import { toast } from '@/ui/toast';
import { attempt } from './items';
import { undoable } from './undo';

/** Storing into the vault has to name the item and the hosts allowed to receive the value. */
export type MoveTarget = { kind: 'variable' } | { kind: 'vault'; name: string; domains: string[] };

/** One store in one workspace. A missing `root` is the open workspace. */
export interface Done {
  root?: string | undefined;
  moved: ScanMoved;
}

/** Stores the chosen places. In the open workspace the edited drafts are changed too. */
export async function move(
  spots: ScanSpotRef[],
  target: MoveTarget,
  root?: string,
): Promise<ScanMoved> {
  const chosen = spots.map(({ item, pointer, from }) => ({ item, pointer, from }));
  if (root) return call('scan.move', { root, drafts: [], places: chosen, target });
  return changeTogether(async (drafts) => {
    const result = await call('scan.move', { drafts, places: chosen, target });
    return { result, items: result.items };
  });
}

async function undoOne({ root, moved: { undo: token } }: Done): Promise<number> {
  if (root) return (await call('scan.undo', { root, token, drafts: [] })).changed.length;
  return changeTogether(async (drafts) => {
    const result = await call('scan.undo', { token, drafts });
    return { result: result.changed.length, items: result.items };
  });
}

async function takeBack(done: Done[]): Promise<void> {
  await attempt(t("Couldn't undo"), async () => {
    let changed = 0;
    for (const one of done.toReversed()) changed += await undoOne(one);
    if (changed) {
      toast(
        t('{count} {count:item was|items were} edited since, so left as they are', {
          count: changed,
        }),
        {
          kind: 'warn',
        },
      );
    }
  });
}

export function announce(done: Done[]): void {
  const moved = done.flatMap((one) => one.moved.moved);
  const left = done.flatMap((one) => one.moved.left);
  const count = moved.reduce((sum, one) => sum + one.places, 0);
  const names = [...new Set(moved.map((one) => one.name))].join(', ');
  const title = t('Kept in {name}, replaced {count} {count:place|places}', { name: names, count });
  const [first] = left;
  undoable(title, () => takeBack(done), {
    description: first
      ? t(
          '{count} {count:place|places} could not be replaced, for example in “{name}”. Edit by hand.',
          {
            count: left.length,
            name: first.name,
          },
        )
      : undefined,
  });
}
