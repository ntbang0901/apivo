import type { Absorb, Absorbed, Receipt } from '@/engine/api';
import { call } from '@/engine/client';
import { leftBehind } from '@/features/parts/leftBehind';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { followDraft } from '@/state/docs';
import { writeNow } from '@/state/later';
import { recallAll, restoreAll } from '@/state/memory';
import { bringBack, type Carried, carried } from '@/state/scratch';
import { openScratch, openWorkspace, useSession } from '@/state/session';
import { removeTab } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { lastPart } from '@/state/workspaces';
import { toastError } from '@/ui/toast';

/** Chuyển những gì đã chọn trong khu nháp sang workspace ở `path`, rồi sang đó. */
export async function absorbScratch(path: string, what: Omit<Absorb, 'to'>): Promise<void> {
  const here = carried();
  // Chữ đang gõ phải vào nháp trước khi nháp được mang đi.
  await writeNow();
  if (!(await openWorkspace(path))) return;
  const name = useSession.getState().workspace?.name ?? lastPart(path);
  let done: Absorbed;
  try {
    done = await call('workspace.absorb', { to: path, ...what });
  } catch (error) {
    if (await openScratch()) await bringBack(here);
    toastError(t("Couldn't move the scratch space"), error);
    return;
  }
  const { receipt, keptGlobals, keptFiles } = done;
  await Promise.all([reloadTree(), ...receipt.drafts.map(followDraft)]);
  const moved = what.drafts ? await bringBack(here) : { tabs: [], notes: {} };
  const said = [
    keptGlobals.length > 0 &&
      t('“{name}” keeps its own value for: {names}', { name, names: keptGlobals.join(', ') }),
    leftBehind([], 0, keptFiles),
  ].filter(Boolean);
  const description = said.join(' · ') || undefined;
  undoable(
    t('Moved the scratch space into “{name}”', { name }),
    () => giveBack(receipt, here, moved),
    {
      description,
    },
  );
}

async function giveBack(
  receipt: Receipt,
  here: Carried,
  moved: Pick<Carried, 'tabs' | 'notes'>,
): Promise<void> {
  // Có thể người dùng đã gõ tiếp ở workspace nhận.
  const latest = recallAll('workspace', (key) => key in moved.notes);
  try {
    await writeNow();
    await call('workspace.unabsorb', { receipt });
  } catch (error) {
    toastError(t("Couldn't undo"), error);
    return;
  }
  for (const tab of moved.tabs) removeTab(tab);
  restoreAll('workspace', Object.fromEntries(Object.keys(latest).map((key) => [key, null])));
  if (await openScratch()) await bringBack({ ...here, notes: { ...here.notes, ...latest } }, true);
}
