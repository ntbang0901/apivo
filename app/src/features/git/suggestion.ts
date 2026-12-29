import type { ChangeAction, FileChange } from '@/engine/api';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';

const ONE: Record<ChangeAction, (name: string) => string> = {
  added: (name) => t('Add {name}', { name }),
  changed: (name) => t('Update {name}', { name }),
  removed: (name) => t('Delete {name}', { name }),
  moved: (name) => t('Move {name}', { name }),
  conflict: (name) => t('Merge {name}', { name }),
};

const MANY: Record<ChangeAction, (count: number) => string> = {
  added: (count) => t('Add {count} {count:item|items}', { count }),
  changed: (count) => t('Update {count} {count:item|items}', { count }),
  removed: (count) => t('Delete {count} {count:item|items}', { count }),
  moved: (count) => t('Move {count} {count:item|items}', { count }),
  conflict: (count) => t('Merge {count} {count:item|items}', { count }),
};

/** A commit message suggested from what is selected. */
export function suggestion(changes: FileChange[]): string {
  const [first] = changes;
  if (!first) return '';
  if (changes.length === 1) return ONE[first.action](namedOr(first.name));
  const same = changes.every(({ action }) => action === first.action);
  const text = same
    ? MANY[first.action](changes.length)
    : t('Update {count} {count:item|items}', { count: changes.length });
  const [group] = first.trail;
  const inOne = group && changes.every(({ trail }) => trail[0] === group);
  return inOne ? t('{what} in {group}', { what: text, group }) : text;
}
