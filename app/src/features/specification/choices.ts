import type { SpecApplyParams, SpecChange } from '@/engine/api';
import { t } from '@/i18n';

/**
 * What the user answered. Kept by what a change is about, not by its number, so answers survive a
 * comparison made again.
 */
export interface Choices {
  /** Changes and new requests not to bring in. */
  off: ReadonlySet<string>;
  /** Decisions where the specification wins. */
  theirs: ReadonlySet<string>;
  /** Decisions where the user's version stays for good. One in neither set is asked again. */
  mine: ReadonlySet<string>;
  /** New operations not to be offered again. */
  leftOut: ReadonlySet<string>;
}

export const NO_CHOICES: Choices = {
  off: new Set(),
  theirs: new Set(),
  mine: new Set(),
  leftOut: new Set(),
};

export const keyOf = ({ kind, id, at, parts }: SpecChange): string =>
  [kind, id, at, ...parts.map((part) => `${part.area} ${part.name}`)].join('|');

export function toggled(set: ReadonlySet<string>, key: string, isIn: boolean): Set<string> {
  const next = new Set(set);
  if (isIn) next.add(key);
  else next.delete(key);
  return next;
}

/** Whether a row with a checkbox is ticked. */
export function isTaken(change: SpecChange, choices: Choices): boolean {
  const key = keyOf(change);
  if (change.kind === 'decision') return choices.theirs.has(key);
  return !choices.off.has(key) && !choices.leftOut.has(key);
}

/** Which side a decision went to, empty while the user has not said. */
export function answerOf(change: SpecChange, choices: Choices): 'mine' | 'theirs' | '' {
  const key = keyOf(change);
  if (choices.theirs.has(key)) return 'theirs';
  return choices.mine.has(key) ? 'mine' : '';
}

export function toApply(
  comparison: string,
  changes: SpecChange[],
  choices: Choices,
): Required<SpecApplyParams> {
  const taken = changes.filter(
    (one) => one.kind !== 'gone' && one.kind !== 'match' && isTaken(one, choices),
  );
  const kept = changes.filter((one) => answerOf(one, choices) === 'mine');
  const leftOut = changes.filter((one) => one.kind === 'new' && choices.leftOut.has(keyOf(one)));
  return {
    comparison,
    changes: taken.map((one) => one.n),
    keep: kept.map((one) => one.n),
    leaveOut: leftOut.map((one) => one.n),
  };
}

/** The words of the main button, which never promises more than it does. */
export function applyLabel({ changes, keep, leaveOut }: Required<SpecApplyParams>): string {
  if (changes.length) {
    return t('Apply {count} {count:change|changes}', { count: changes.length });
  }
  if (keep.length) return t('Keep my versions');
  return leaveOut.length ? t('Leave these out') : t('Done');
}

export type Group = 'decide' | 'changed' | 'new' | 'gone' | 'sample';

export const GROUPS: Group[] = ['decide', 'changed', 'new', 'gone', 'sample'];

export function groupOf({ kind, sample }: SpecChange): Group {
  if (kind === 'decision' || kind === 'match') return 'decide';
  if (kind === 'new' || kind === 'gone') return kind;
  return sample ? 'sample' : 'changed';
}

export function groupTitle(group: Group): string {
  switch (group) {
    case 'decide':
      return t('Needs a decision');
    case 'changed':
      return t('Changed§specification');
    case 'new':
      return t('New');
    case 'gone':
      return t('Not in the specification');
    case 'sample':
      return t('Sample data only');
  }
}

export type Row =
  { group: Group; count: number; isOpen: boolean } | { group: Group; change: SpecChange };

/** The list as shown: a head for each group that has changes, then its changes unless folded. */
export function rowsOf(changes: SpecChange[], folded: ReadonlySet<Group>): Row[] {
  return GROUPS.flatMap((group): Row[] => {
    const inside = changes.filter((one) => groupOf(one) === group);
    if (!inside.length) return [];
    const isOpen = !folded.has(group);
    const head = { group, count: inside.length, isOpen };
    return isOpen ? [head, ...inside.map((change) => ({ group, change }))] : [head];
  });
}
