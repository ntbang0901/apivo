import type { DatasetDoc, DatasetFormat, SourceDoc, ViewDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { openItem } from '@/state/tabs';
import { attempt, createItem } from '../parts/items';
import { addSource } from './AddSourceDialog';
import { formatOf, tellWritten } from './formats';
import { inWorkspace } from './paths';
import { type Picked, pick, useDatasets } from './state';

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
  const [path] = await platform.pickFiles({ title: t('Choose a data file'), types: [DATA_FILES] });
  return path ?? null;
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

/** Hỏi một file rồi thêm nó vào dataset. */
export async function addFile(id: string): Promise<void> {
  const path = await pickDataFile();
  if (path) await addSource({ path, dataset: id, dropped: false });
}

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
  const made = await attempt(t("Couldn't create it"), () => call('dataset.sample'));
  if (made) openDataset(made.id);
}

export async function exportResult(
  result: string,
  name: string,
  chosen: DatasetFormat,
): Promise<void> {
  const path = await platform.pickSavePath({
    title: t('Export result'),
    name: `${name}.${chosen}`,
  });
  if (!path) return;
  const saved = await attempt(t('Could not export'), () =>
    call('dataset.save', { result, path, format: formatOf(path, chosen) }),
  );
  if (saved) tellWritten(saved.rows, path);
}
