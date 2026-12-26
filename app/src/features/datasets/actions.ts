import type { DatasetDoc, SourceDoc, ViewDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { save } from '@/shell/saving';
import { docOf, editDoc, openDoc } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { attempt, createItem } from '../parts/items';
import { undoable } from '../parts/undo';
import { addSource } from './AddSourceDialog';
import { inWorkspace } from './paths';
import { adoptRun, type Picked, pick, runKey, useDatasets } from './state';

export const DATA_FILES = {
  name: 'CSV, JSON, Excel',
  extensions: [
    'csv',
    'tsv',
    'txt',
    'json',
    'ndjson',
    'jsonl',
    'xlsx',
    'xlsm',
    'xlsb',
    'xls',
    'ods',
  ],
};

/** File lớn hơn thế không tự chép vào workspace: Git giữ mọi phiên bản của nó. */
export const COPIED = 5 * 1024 * 1024;

/** Đường dẫn để ghi vào dataset cho file vừa chọn: file nhỏ ở ngoài thì chép vào workspace. */
export async function keptPath(root: string, path: string): Promise<string> {
  const inside = inWorkspace(root, path);
  if (inside !== null) return inside;
  const { size } = await call('dataset.look', { path, options: {} });
  if (size < COPIED) return (await call('dataset.take', { path })).path;
  await call('dataset.trust', { path });
  return path;
}

export function openDataset(id: string, part?: Picked): void {
  if (part) pick(id, part);
  useDatasets.setState(({ unfolded }) => ({ unfolded: { ...unfolded, [id]: true } }));
  openItem(id);
}

export async function pickDataFile(): Promise<string | null> {
  const [path] = await platform.pickFiles({ title: t('Chọn file dữ liệu'), types: [DATA_FILES] });
  return path ?? null;
}

/** Dataset đang đọc, mở nó nếu chưa mở. */
async function read(id: string): Promise<DatasetDoc | null> {
  await openDoc(id);
  const doc = docOf(id)?.doc;
  return doc?.kind === 'dataset' ? doc : null;
}

/** Sửa dataset rồi ghi ngay: thêm, đổi tên hay bỏ một phần là việc người dùng coi như đã xong. */
export async function change(
  id: string,
  next: (doc: DatasetDoc) => Partial<DatasetDoc>,
): Promise<boolean> {
  if (!(await read(id))) return false;
  editDoc<'dataset'>(id, next);
  return (await save(id)) !== null;
}

/** Tên của mọi nguồn và view. Hai thứ trong một dataset không được cùng tên. */
export const namesIn = (doc: Pick<DatasetDoc, 'sources' | 'views'>): string[] =>
  [...doc.sources, ...doc.views].map(({ name }) => name);

/** Tên bảng gọi được trong SQL mà không cần nháy, không trùng tên đang có. */
export function freeSourceName(wanted: string, taken: string[]): string {
  const stem = wanted
    .replace(/\.[^.]*$/, '')
    .replace(/[^\p{L}\p{N}_]+/gu, '_')
    .replace(/^_+|_+$/g, '');
  const base = /^\p{L}|^_/u.test(stem) ? stem : `data_${stem}`.replace(/_$/, '');
  const used = new Set(taken.map((name) => name.toLowerCase()));
  let name = base;
  for (let number = 2; used.has(name.toLowerCase()); number++) name = `${base}_${number}`;
  return name;
}

export const freeViewName = (wanted: string, taken: string[]): string => {
  const used = new Set(taken.map((name) => name.toLowerCase()));
  let name = wanted;
  for (let number = 2; used.has(name.toLowerCase()); number++) name = `${wanted} ${number}`;
  return name;
};

export async function newFromFile(): Promise<void> {
  const path = await pickDataFile();
  if (path) await addSource({ path, dataset: null, dropped: false });
}

/** Dataset mới giữ đúng một nguồn. */
export async function createDataset(
  name: string,
  source: SourceDoc,
  views: ViewDoc[],
  open: boolean,
): Promise<string | null> {
  const doc = { kind: 'dataset' as const, name, description: '', sources: [source], views };
  const id = await createItem(doc, {});
  if (id && open) openDataset(id, { kind: 'source', id: source.id });
  return id;
}

export async function useSample(): Promise<void> {
  const made = await attempt(t('Chưa tạo được'), () => call('dataset.sample'));
  if (made) openDataset(made.id);
}

export async function saveView(id: string, name: string, query: string): Promise<void> {
  const view = { id: crypto.randomUUID(), name, description: '', query };
  if (await change(id, (doc) => ({ views: [...doc.views, view] }))) {
    adoptRun(runKey(id, { kind: 'draft' }), runKey(id, { kind: 'view', id: view.id }), query);
    openDataset(id, { kind: 'view', id: view.id });
  }
}

export async function renamePart(
  id: string,
  kind: 'source' | 'view',
  part: string,
  name: string,
): Promise<void> {
  const doc = await read(id);
  if (!doc) return;
  if (kind === 'view') {
    await change(id, ({ views }) => ({
      views: views.map((view) => (view.id === part ? { ...view, name } : view)),
    }));
    return;
  }
  // Tên bảng đổi thì các view đang đọc nó cũng phải đổi theo.
  const renamed = await attempt(t('Chưa đổi được tên'), () =>
    call('dataset.renameSource', { doc, source: part, name }),
  );
  if (renamed) await change(id, () => ({ sources: renamed.sources, views: renamed.views }));
}

export async function removePart(id: string, kind: 'source' | 'view', part: string): Promise<void> {
  const doc = await read(id);
  const found = (kind === 'source' ? doc?.sources : doc?.views)?.find(({ id }) => id === part);
  if (!doc || !found) return;
  const usage = await attempt(t('Chưa xóa được'), () => call('dataset.usage', { id, doc, part }));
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
  const list = kind === 'source' ? 'sources' : 'views';
  const before = doc[list];
  const done = await change(id, (doc) => ({
    [list]: doc[list].filter((one) => one.id !== part),
  }));
  if (!done) return;
  undoable(
    kind === 'source'
      ? t('Đã bỏ nguồn “{name}”. File dữ liệu vẫn còn.', { name: found.name })
      : t('Đã bỏ view “{name}”', { name: found.name }),
    () => change(id, () => ({ [list]: before })),
  );
}

export async function exportResult(result: string, name: string): Promise<void> {
  const path = await platform.pickSavePath({ title: t('Xuất kết quả'), name: `${name}.csv` });
  if (!path) return;
  const end = path.split('.').pop()?.toLowerCase();
  const format = end === 'json' || end === 'ndjson' || end === 'sql' ? end : 'csv';
  const saved = await attempt(t('Chưa xuất được'), () =>
    call('dataset.save', { result, path, format }),
  );
  if (saved) {
    toast(t('Đã xuất {count} dòng', { count: saved.rows }), {
      description: path,
      action: { label: t('Hiện file'), run: () => void platform.reveal(path) },
    });
  }
}
