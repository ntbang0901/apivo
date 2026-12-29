import type { FileChange } from '@/engine/api';
import { t } from '@/i18n';

export interface Group {
  name: string;
  changes: FileChange[];
}

function groupOf({ kind, trail, own, paths }: FileChange): string {
  if (!own) return t('Other files in the folder');
  if (kind === 'environment') return t('Environments');
  // Includes CSV and JSON files datasets read.
  if (paths[0]?.startsWith('datasets/')) return t('Data');
  return trail[0] ?? 'Workspace';
}

/** Grouped by collection. Files the app did not write come last. */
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

/** The path to the item under the group name: the folders in between. */
export const pathIn = ({ trail, kind }: FileChange): string => {
  // A collection's or folder's path ends with its own name.
  const own = kind === 'collection' || kind === 'folder';
  return trail.slice(1, own ? -1 : undefined).join(' / ');
};
