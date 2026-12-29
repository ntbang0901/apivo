import { create } from 'zustand';
import type { HistoryEntry, HistoryFilter, HistoryOutcome } from '@/engine/api';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { nameOf, nodeOf } from '@/state/tree';
import { EVERYTHING, openFeed } from './feeds';

export interface Filter {
  text: string;
  method: string | null;
  outcome: HistoryOutcome | null;
  kept: boolean;
  /** Collection ID. */
  within: string | null;
}

export const NO_FILTER: Filter = {
  text: '',
  method: null,
  outcome: null,
  kept: false,
  within: null,
};

/** The filter and selected rows of the History section in the sidebar. */
export const useHistoryView = create<{
  filter: Filter;
  selected: ReadonlySet<number>;
  /** The row arrow keys move from. */
  cursor: number | null;
  /** The fixed end when selecting a range with Shift. */
  anchor: number | null;
}>(() => ({ filter: NO_FILTER, selected: new Set(), cursor: null, anchor: null }));

export const isFiltering = ({ text, method, outcome, kept, within }: Filter): boolean =>
  Boolean(text.trim() || method || outcome || kept || within);

function paramsOf({ text, method, outcome, kept, within }: Filter): HistoryFilter {
  return {
    ...(text.trim() ? { text } : {}),
    ...(method ? { method } : {}),
    ...(outcome ? { outcome } : {}),
    ...(kept ? { kept } : {}),
    ...(within ? { within } : {}),
  };
}

/** Fast typing searches only once. */
const TYPING_DELAY = 120;
let typing: ReturnType<typeof setTimeout> | undefined;

export function showHistory(): void {
  clearTimeout(typing);
  void openFeed(EVERYTHING, paramsOf(useHistoryView.getState().filter));
}

export function changeFilter(change: Partial<Filter>): void {
  useHistoryView.setState(({ filter }) => ({ filter: { ...filter, ...change } }));
  clearTimeout(typing);
  if (change.text) typing = setTimeout(showHistory, TYPING_DELAY);
  else showHistory();
}

let isAskedToFocus = false;

/** Opened by shortcut, focus has to go to the search box, or it takes many Tabs to reach it. */
export function askForFocus(): void {
  isAskedToFocus = true;
}

export function takeFocus(): boolean {
  const asked = isAskedToFocus;
  isAskedToFocus = false;
  return asked;
}

export const clearFilter = (): void => changeFilter(NO_FILTER);

export function outcomeName(outcome: HistoryOutcome): string {
  return {
    success: t('Success'),
    clientError: t('4xx errors'),
    serverError: t('5xx errors'),
    noResponse: t('No response received'),
  }[outcome];
}

function placeName(id: string): string {
  const node = nodeOf(id);
  return node ? nameOf(node) : t('Deleted collection');
}

/**
 * The filter written out, so it is not forgotten that the list is filtered. The search text is visible in the
 * box.
 */
export function filterWords({ method, outcome, kept, within }: Filter): string[] {
  return [
    method,
    outcome && outcomeName(outcome),
    kept && t('Pinned'),
    within && placeName(within),
  ].filter((word) => typeof word === 'string');
}

export function select(ids: number[], cursor = ids.at(-1) ?? null): void {
  useHistoryView.setState({ selected: new Set(ids), cursor, anchor: cursor });
}

export function toggle(id: number): void {
  useHistoryView.setState(({ selected }) => {
    const next = new Set(selected);
    if (!next.delete(id)) next.add(id);
    return { selected: next, cursor: id, anchor: id };
  });
}

/** Selects from the fixed end to this row. */
export function extendTo(id: number, entries: HistoryEntry[]): void {
  const { anchor } = useHistoryView.getState();
  const at = (one: number | null) => entries.findIndex((entry) => entry.id === one);
  const [from, to] = [at(anchor), at(id)];
  if (from < 0 || to < 0) {
    select([id]);
    return;
  }
  const range = entries.slice(Math.min(from, to), Math.max(from, to) + 1);
  useHistoryView.setState({ selected: new Set(range.map((entry) => entry.id)), cursor: id });
}

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useHistoryView.setState({ filter: NO_FILTER, selected: new Set(), cursor: null, anchor: null });
});
