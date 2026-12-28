import type { FileChange } from '@/engine/api';
import { t } from '@/i18n';

export interface Group {
  name: string;
  changes: FileChange[];
}

function groupOf({ kind, trail, own, paths }: FileChange): string {
  if (!own) return t('Other files in the folder');
  if (kind === 'environment') return t('Environments');
  // Gồm cả file CSV, JSON mà dataset đọc.
  if (paths[0]?.startsWith('datasets/')) return t('Data');
  return trail[0] ?? 'Workspace';
}

/** Gom theo collection. File không do app ghi ra đứng cuối. */
export function grouped(changes: FileChange[]): Group[] {
  const groups = new Map<string, Group>();
  for (const change of changes.toSorted((a, b) => Number(b.own) - Number(a.own))) {
    const name = groupOf(change);
    const group = groups.get(name) ?? { name, changes: [] };
    group.changes.push(change);
    groups.set(name, group);
  }
  return [...groups.values()];
}

/** Đường tới phần tử ở dưới tên nhóm: các folder nằm giữa. */
export const pathIn = ({ trail, kind }: FileChange): string => {
  // Đường của collection và folder kết thúc bằng chính tên nó.
  const own = kind === 'collection' || kind === 'folder';
  return trail.slice(1, own ? -1 : undefined).join(' / ');
};
