import type { DatasetDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc, openDoc } from '@/state/docs';
import { nodeOf } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import { attempt, removeItems } from '../parts/items';
import { undoable } from '../parts/undo';
import { openDataset } from './actions';
import { adoptRun, type Picked, runKey, writeDraft } from './state';

type Change = (doc: DatasetDoc) => Partial<DatasetDoc>;
type Part = 'source' | 'view';

const datasetOf = (doc: unknown): DatasetDoc | null =>
  (doc as { kind?: string } | undefined)?.kind === 'dataset' ? (doc as DatasetDoc) : null;

/** Bản đang sửa và bản trong file, mở dataset nếu chưa mở. */
async function read(id: string): Promise<{ draft: DatasetDoc; saved: DatasetDoc } | null> {
  await openDoc(id);
  const open = docOf(id);
  const draft = datasetOf(open?.doc);
  return draft && { draft, saved: datasetOf(open?.saved?.doc) ?? draft };
}

/**
 * Thêm, đổi tên hay bỏ một phần là việc người dùng coi như đã xong, nên ghi ngay vào file. Câu đang
 * viết dở ở view khác vẫn là chữ chưa lưu. `next` được gọi cho cả file lẫn bản đang sửa.
 */
export async function change(id: string, next: Change): Promise<boolean> {
  const done = await attempt(t('Chưa lưu được'), async () => {
    await amendItem<'dataset'>(id, (doc) => ({ ...doc, ...next(doc) }));
    return true;
  });
  return done !== null;
}

const writeQuery = (id: string, view: string, query: string): void =>
  editDoc<'dataset'>(id, ({ views }) => ({
    views: views.map((one) => (one.id === view ? { ...one, query } : one)),
  }));

/** Câu đang viết ở `from` thành view mới. Chữ đã sang view mới thì chỗ cũ trở về như trong file. */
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
  // Tên bảng đổi thì các view đang đọc nó cũng phải đổi theo, cả câu trong file lẫn câu đang sửa.
  const queries = await attempt(t('Chưa đổi được tên'), async () => {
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
  const usage = await attempt(t('Chưa xóa được'), () =>
    call('dataset.usage', { id, doc: docs.draft, part }),
  );
  if (!usage) return;
  const users = [...usage.views, ...usage.runs];
  if (users.length) {
    const sure = await confirm({
      title:
        kind === 'source'
          ? t('Bỏ nguồn “{name}”?', { name: found.name })
          : t('Bỏ view “{name}”?', { name: found.name }),
      message: t('Những chỗ này đang dùng nó và sẽ không chạy được: {users}.', {
        users: users.join(', '),
      }),
      confirmLabel: kind === 'source' ? t('Bỏ nguồn') : t('Bỏ view'),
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
      ? t('Đã bỏ nguồn “{name}”. File dữ liệu vẫn còn.', { name: found.name })
      : t('Đã bỏ view “{name}”', { name: found.name }),
    async () => {
      await change(id, (doc) => ({ [list]: doc[list].toSpliced(at, 0, found as never) }));
      if (typed !== undefined) writeQuery(id, part, typed);
    },
  );
}

/** Xóa thì vào thùng rác nên không hỏi, trừ khi có cách chạy đã lưu sẽ hỏng theo. */
export async function removeDataset(id: string): Promise<void> {
  // File đang hỏng thì không kể được ai dùng nó, và vẫn phải xóa được.
  const usage = await call('dataset.usage', { id }).catch(() => null);
  if (usage?.runs.length) {
    const sure = await confirm({
      title: t('Xóa dataset “{name}”?', { name: nodeOf(id)?.name ?? '' }),
      message: t('Những cách chạy này đang lấy dữ liệu từ nó: {runs}.', {
        runs: usage.runs.join(', '),
      }),
      confirmLabel: t('Xóa'),
      danger: true,
    });
    if (!sure) return;
  }
  await removeItems([id]);
}
