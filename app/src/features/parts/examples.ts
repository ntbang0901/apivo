import type { ExampleDoc, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc } from '@/state/docs';
import { isDraft } from '@/state/drafts';
import { EXAMPLE, editExample, examplesIn } from '@/state/examples';
import { allTabs, removeTab } from '@/state/tabs';
import { attempt } from './items';
import { undoable } from './undo';

type Own = (id: string) => string;
/** `own` gives an example's ID as it is now. */
type Work = (examples: ExampleDoc[], own: Own) => ExampleDoc[];

interface Changed {
  old: ExampleDoc[];
  own: Own;
}

const isShared = ({ link }: RequestDoc) => Boolean(link && !link.own.includes('examples'));

/**
 * Changes a request's example list right in the file; unsaved text elsewhere stays unsaved. A request without
 * a file changes its draft. `null` when it cannot be changed.
 *
 * A request following an original shows the original's examples. Editing them here starts its own examples,
 * so they need new IDs to not mix with the original's.
 */
export async function changeExamples(request: string, work: Work): Promise<Changed | null> {
  const fresh = new Map<string, string>();
  const own: Own = (id) => fresh.get(id) ?? id;
  const open = docOf(request);
  if (isDraft(open)) {
    const old = examplesIn(open);
    editDoc<'request'>(request, { examples: work(old, own) });
    return { old, own };
  }
  const renew = (one: ExampleDoc): ExampleDoc => {
    const id = fresh.get(one.id) ?? crypto.randomUUID();
    fresh.set(one.id, id);
    return { ...one, id };
  };
  let old: ExampleDoc[] | null = null;
  await attempt(t("Couldn't change the example"), () =>
    amendItem<'request'>(request, (doc) => {
      const list = isShared(doc) ? doc.examples.map(renew) : doc.examples;
      old ??= list;
      return { ...doc, examples: work(list, own) };
    }),
  );
  return old && { old, own };
}

const takenName = (name: string, taken: string[]): string => {
  if (!taken.includes(name)) return name;
  let count = 2;
  while (taken.includes(`${name} ${count}`)) count += 1;
  return `${name} ${count}`;
};

/** Named by status code, with a number when the name is taken. */
export function suggestExampleName(status: number, reason: string, list: { name: string }[]) {
  const name = [status || '', reason].join(' ').trim() || t('New example');
  return takenName(
    name,
    list.map((one) => one.name),
  );
}

/** `false` when not saved. */
export async function addExample(request: string, example: ExampleDoc): Promise<boolean> {
  return (await changeExamples(request, (list) => [...list, example])) !== null;
}

/** Edits an example right in the file, for work done outside its editor. Returns the old version. */
export async function amendExample(
  request: string,
  id: string,
  change: (example: ExampleDoc) => Partial<ExampleDoc>,
): Promise<ExampleDoc | null> {
  const changed = await changeExamples(request, (list, own) =>
    list.map((one) => (one.id === own(id) ? { ...one, ...change(one) } : one)),
  );
  return changed?.old.find((one) => one.id === changed.own(id)) ?? null;
}

export async function renameExample(request: string, id: string, name: string): Promise<void> {
  await amendExample(request, id, () => ({ name }));
}

/** A request has only one baseline, so setting this one removes the old. */
export async function setBaseline(request: string, id: string, isOn: boolean): Promise<void> {
  const changed = await changeExamples(request, (list, own) =>
    list.map((one) => ({ ...one, baseline: isOn && one.id === own(id) })),
  );
  if (!changed) return;
  const { old, own } = changed;
  const name = old.find((one) => one.id === own(id))?.name ?? '';
  const before = new Set(old.filter(({ baseline }) => baseline).map((one) => one.id));
  undoable(
    isOn
      ? t('“{name}” is now the baseline of the request', { name })
      : t('“{name}” is no longer the baseline', { name }),
    () =>
      changeExamples(request, (list) =>
        list.map((one) => ({ ...one, baseline: before.has(one.id) })),
      ),
  );
}

/** Returns the IDs of the copies, empty when duplicating failed. */
export async function duplicateExamples(request: string, ids: string[]): Promise<string[]> {
  const copies = ids.map((id) => ({ of: id, id: crypto.randomUUID() }));
  const changed = await changeExamples(request, (list, own) =>
    list.flatMap((one) => {
      const copy = copies.find(({ of }) => own(of) === one.id);
      const name = t('{name} (copy)', { name: one.name }).trim();
      return copy ? [one, { ...one, id: copy.id, name, baseline: false }] : [one];
    }),
  );
  return changed ? copies.map(({ id }) => id) : [];
}

export async function removeExamples(request: string, ids: string[]): Promise<void> {
  const typed = examplesIn(docOf(request)).filter(({ id }) => ids.includes(id));
  const goneWith = (own: Own) => {
    const gone = new Set(ids.map(own));
    return ({ id }: { id: string }) => gone.has(id);
  };
  const changed = await changeExamples(request, (list, own) => {
    const isGone = goneWith(own);
    return list.filter((one) => !isGone(one));
  });
  if (!changed) return;
  const { old, own } = changed;
  const isGone = goneWith(own);
  // The request's unsaved text stays; only the example's tab has nothing left to show.
  for (const tab of allTabs()) if (tab.type === EXAMPLE && isGone(tab)) removeTab(tab, true);
  const title =
    ids.length === 1
      ? t('Deleted the example “{name}”', { name: old.find(isGone)?.name ?? '' })
      : t('Deleted {count} {count:example|examples}', { count: ids.length });
  // Only adds back the deleted examples, so ones saved meanwhile are not lost.
  undoable(title, async () => {
    await changeExamples(request, (now) => {
      const next = [...now];
      old.forEach((example, index) => {
        if (isGone(example)) next.splice(Math.min(index, next.length), 0, example);
      });
      return next;
    });
    // If the example had unsaved text when deleted, that comes back too, still unsaved.
    for (const example of typed) {
      const id = own(example.id);
      editExample(id, { ...example, id });
    }
  });
}

/** `index` counts while the examples are still in their old places, as when moving tree items. */
export async function moveExamples(request: string, ids: string[], index: number): Promise<void> {
  await reorderExamples(request, (list, own) => {
    const moving = new Set(ids.map(own));
    const isMoving = ({ id }: ExampleDoc) => moving.has(id);
    const stay = (part: ExampleDoc[]) => part.filter((one) => !isMoving(one));
    return [...stay(list.slice(0, index)), ...list.filter(isMoving), ...stay(list.slice(index))];
  });
}

export async function reorderExamples(request: string, work: Work, title = ''): Promise<void> {
  const changed = await changeExamples(request, work);
  if (!changed) return;
  const place = new Map(changed.old.map(({ id }, index) => [id, index]));
  const rank = ({ id }: ExampleDoc) => place.get(id) ?? place.size;
  const back = () => changeExamples(request, (list) => list.toSorted((a, b) => rank(a) - rank(b)));
  undoable(title, back, { quiet: !title });
}
