/**
 * Reading place and undo history of the editors taken off the page. Each entry holds the editor's whole text,
 * so the size is counted too, not just the number of entries.
 */
import type { ChangeSet, EditorSelection, StateEffect, Text } from '@codemirror/state';
import type { DecorationSet } from '@codemirror/view';
import { allTabs, useTabs } from '@/state/tabs';

export interface Saved {
  doc: Text;
  selection: EditorSelection;
  /** Keeps the value itself rather than JSON: JSON loses the steps that change no text. */
  history: unknown;
  folds: DecorationSet;
  scroll: StateEffect<unknown>;
}

/** Undo steps keep the deleted text, so an editor that is empty now can still be heavy. */
function weigh({ doc, history }: Saved): number {
  let weight = doc.length;
  const { done, undone } = history as Record<'done' | 'undone', { changes?: ChangeSet }[]>;
  for (const { changes } of [...done, ...undone]) {
    changes?.iterChanges((_from, _to, _start, _end, inserted) => {
      weight += inserted.length;
    });
  }
  return weight;
}

const KEPT = 60;
/** Characters of all entries together. */
const KEPT_LENGTH = 8 * 1024 * 1024;
/** Text longer than this is not worth keeping for a closed tab. */
const LARGE = 1024 * 1024;

const saved = new Map<string, Saved & { weight: number }>();

export const savedState = (key: string): Saved | undefined => saved.get(key);

export function saveState(key: string, state: Saved): void {
  saved.delete(key);
  saved.set(key, { ...state, weight: weigh(state) });
  let total = 0;
  for (const { weight } of saved.values()) total += weight;
  // The entry just written is last, so it stays even when it alone is over the limit.
  for (const [oldest, { weight }] of saved) {
    if (saved.size <= 1 || (saved.size <= KEPT && total <= KEPT_LENGTH)) break;
    saved.delete(oldest);
    total -= weight;
  }
}

useTabs.subscribe(({ model }, { model: before }) => {
  if (model === before) return;
  const open = new Set(allTabs(model).map((tab) => tab.id));
  const closed = allTabs(before).filter((tab) => !open.has(tab.id));
  if (!closed.length) return;
  // An editor still on the page only stores its text after this render.
  setTimeout(() => {
    for (const [key, { weight }] of saved) {
      if (weight > LARGE && closed.some(({ id }) => key.split(' ').includes(id))) saved.delete(key);
    }
  });
});
