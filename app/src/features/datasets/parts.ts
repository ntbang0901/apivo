import type { DatasetDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc, openDoc } from '@/state/docs';
import { confirm } from '@/ui/dialogs';
import { attempt, nodeName, removeItems } from '../parts/items';
import { undoable } from '../parts/undo';
import { openDataset } from './actions';
import { adoptRun, type Picked, runKey, writeDraft } from './state';

type Change = (doc: DatasetDoc) => Partial<DatasetDoc>;
type Part = 'source' | 'view';

const datasetOf = (doc: unknown): DatasetDoc | null =>
  (doc as { kind?: string } | undefined)?.kind === 'dataset' ? (doc as DatasetDoc) : null;

/** The edited version and the file version, opening the dataset if needed. */
async function read(id: string): Promise<{ draft: DatasetDoc; saved: DatasetDoc } | null> {
  await openDoc(id);
  const open = docOf(id);
  const draft = datasetOf(open?.doc);
  return draft && { draft, saved: datasetOf(open?.saved?.doc) ?? draft };
}

/**
 * Adding, renaming or removing a part is finished work to the user, so it is written to the file at once.
 * Half-written queries in other views stay unsaved. `next` is applied to both the file and the edited
 * version.
 */
export async function change(id: string, next: Change): Promise<boolean> {
  const done = await attempt(t("Couldn't save"), async () => {
    await amendItem<'dataset'>(id, (doc) => ({ ...doc, ...next(doc) }));
    return true;
  });
  return done !== null;
}

const writeQuery = (id: string, view: string, query: string): void =>
  editDoc<'dataset'>(id, ({ views }) => ({
    views: views.map((one) => (one.id === view ? { ...one, query } : one)),
  }));

/**
 * The query being written at `from` becomes a new view. Once the text has moved, the old slot returns to the
 * file's version.
 */
export async function saveView(
  id: string,
  name: string,
  query: string,
  from: Extract<Picked, { kind: 'view' | 'draft' }>,
): Promise<void> {
  const view = { id: crypto.randomUUID(), name, description: '', query };
  if (!(await change(id, (doc) => ({ views: [...doc.views, view] })))) return;
  if (from.kind === 'draft') writeDraft(id, '');
  else {
    const saved = datasetOf(docOf(id)?.saved?.doc)?.views.find((one) => one.id === from.id);
    if (saved) writeQuery(id, from.id, saved.query);
  }
  adoptRun(runKey(id, from), runKey(id, { kind: 'view', id: view.id }), query);
  openDataset(id, { kind: 'view', id: view.id });
}

export async function renamePart(
  id: string,
  kind: Part,
  part: string,
  name: string,
): Promise<void> {
  if (kind === 'view') {
    await change(id, ({ views }) => ({
      views: views.map((view) => (view.id === part ? { ...view, name } : view)),
    }));
    return;
  }
  const docs = await read(id);
  if (!docs) return;
  // When a table name changes, views reading it change too, both in the file and in the edited query.
  const queries = await attempt(t("Couldn't rename it"), async () => {
    const found = new Map<string, string>();
    for (const doc of [docs.saved, docs.draft]) {
      const { views } = await call('dataset.renameSource', { doc, source: part, name });
      for (const [at, view] of views.entries()) found.set(doc.views[at]?.query ?? '', view.query);
    }
    return found;
  });
  if (!queries) return;
  await change(id, ({ sources, views }) => ({
    sources: sources.map((source) => (source.id === part ? { ...source, name } : source)),
    views: views.map((view) => ({ ...view, query: queries.get(view.query) ?? view.query })),
  }));
}

export async function removePart(id: string, kind: Part, part: string): Promise<void> {
  const list = kind === 'source' ? 'sources' : 'views';
  const docs = await read(id);
  const at = docs?.saved[list].findIndex((one) => one.id === part) ?? -1;
  const found = docs?.saved[list][at];
  if (!docs || !found) return;
  const usage = await attempt(t("Couldn't delete it"), () =>
    call('dataset.usage', { id, doc: docs.draft, part }),
  );
  if (!usage) return;
  const users = [...usage.views, ...usage.runs];
  if (users.length) {
    const sure = await confirm({
      title:
        kind === 'source'
          ? t('Remove source “{name}”?', { name: found.name })
          : t('Remove view “{name}”?', { name: found.name }),
      message: t('These use it and will stop working: {users}.', {
        users: users.join(', '),
      }),
      confirmLabel: kind === 'source' ? t('Remove source') : t('Remove view'),
      danger: true,
    });
    if (!sure) return;
  }
  const typed = docs.draft.views.find((one) => one.id === part)?.query;
  const done = await change(id, (doc) => ({
    [list]: doc[list].filter((one) => one.id !== part),
  }));
  if (!done) return;
  undoable(
    kind === 'source'
      ? t('Removed source “{name}”. The data file is still there.', { name: found.name })
      : t('Removed view “{name}”', { name: found.name }),
    async () => {
      await change(id, (doc) => ({ [list]: doc[list].toSpliced(at, 0, found as never) }));
      if (typed !== undefined) writeQuery(id, part, typed);
    },
  );
}

/** Deleting goes to the trash, so no confirmation, unless a saved run would break. */
export async function removeDataset(id: string): Promise<void> {
  // A broken file cannot say who uses it, and must still be deletable.
  const usage = await call('dataset.usage', { id }).catch(() => null);
  if (usage?.runs.length) {
    const sure = await confirm({
      title: t('Delete dataset “{name}”?', { name: nodeName(id) }),
      message: t('These run configurations read data from it: {runs}.', {
        runs: usage.runs.join(', '),
      }),
      confirmLabel: t('Delete'),
      danger: true,
    });
    if (!sure) return;
  }
  await removeItems([id]);
}
