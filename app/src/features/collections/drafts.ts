import type { Doc, Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { carryReport, placeAt } from '@/shell/saving';
import {
  addDraft,
  docOf,
  editDoc,
  forgetDoc,
  newRequest,
  type OpenDoc,
  rewrite,
} from '@/state/docs';
import { draftOf, shownName } from '@/state/drafts';
import { allTabs, discardTab, openItem, replaceTab } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { revealItem } from './view';

const present = (ids: string[]): OpenDoc[] => ids.flatMap((id) => draftOf(id) ?? []);

const tabOf = (id: string) => ({ type: 'item', id });
const hasTab = (id: string) => allTabs().some((tab) => tab.type === 'item' && tab.id === id);

/** A draft carries everything typed since it got a place in the tree. */
async function draftAgain(draft: OpenDoc, id: string): Promise<OpenDoc> {
  const doc = docOf(id)?.doc ?? (await call('item.read', { id })).doc;
  // The name in the tree was suggested from the URL. If nobody changed it, give the old name back so it keeps
  // following the URL.
  const name = doc.name === shownName(draft) ? draft.doc.name : doc.name;
  return { ...draft, doc: { ...doc, name } as Doc };
}

/** Gives drafts a place in the tree, keeping the names shown. */
export async function placeDrafts(ids: string[], place: Spot): Promise<void> {
  const placed: { draft: OpenDoc; id: string }[] = [];
  await attempt(t("Couldn't save"), async () => {
    let { index } = place;
    for (const draft of present(ids)) {
      const spot = index === undefined ? place : { ...place, index: index++ };
      placed.push({ draft, id: await placeAt(draft.id, spot, shownName(draft)) });
    }
  });
  const [first] = placed;
  if (!first) return;
  revealItem(placed.at(-1)?.id ?? first.id);
  const target = namedOr(nodeOf(place.parent)?.name);
  undoable(
    placed.length === 1
      ? t('Saved “{name}” to “{target}”', { name: shownName(first.draft), target })
      : t('Saved {count} {count:draft|drafts} to “{target}”', { count: placed.length, target }),
    () =>
      attempt(t("Couldn't undo"), async () => {
        for (const { draft, id } of placed) {
          rewrite(await draftAgain(draft, id));
          carryReport(id, draft.id);
          replaceTab(tabOf(id), tabOf(draft.id));
          forgetDoc(id);
          await call('history.adopt', { from: id, to: draft.id }).catch(() => {});
        }
        await call('item.remove', { ids: placed.map(({ id }) => id) });
      }),
  );
}

export function removeDrafts(ids: string[]): void {
  const gone = present(ids).map((draft) => ({ draft, wasOpen: hasTab(draft.id) }));
  const [first] = gone;
  if (!first) return;
  for (const { draft } of gone) discardTab(draft.id);
  undoable(
    gone.length === 1
      ? t('Deleted the draft “{name}”', { name: shownName(first.draft) })
      : t('Deleted {count} {count:draft|drafts}', { count: gone.length }),
    () => {
      for (const { draft, wasOpen } of gone) {
        rewrite(draft);
        if (wasOpen) openItem(draft.id);
      }
    },
  );
}

export function duplicateDrafts(ids: string[]): void {
  for (const { doc, parent } of present(ids)) {
    if (doc.kind === 'request') newRequest(doc, parent);
    else addDraft(doc, parent);
  }
}

export const renameDraft = (id: string, name: string) => editDoc<'request'>(id, { name });
