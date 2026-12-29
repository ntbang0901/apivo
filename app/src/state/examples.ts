import type { Doc, ExampleDoc, TreeNode } from '@/engine/api';
import { docOf, editDoc, type OpenDoc, openDoc, useDocs } from './docs';
import type { TabData } from './tabs';
import { useTree } from './tree';

export const EXAMPLE = 'example';

/** This example list is held by the request itself, not taken from the original it follows. */
const isOwn = (doc: Doc): doc is Extract<Doc, { kind: 'request' }> =>
  doc.kind === 'request' && (!doc.link || doc.link.own.includes('examples'));

export const examplesIn = (open: OpenDoc | undefined): ExampleDoc[] =>
  open?.doc.kind === 'request' ? open.doc.examples : [];

/**
 * The request holding this example. Requests following an original show the same examples, but the original
 * is where they are edited.
 */
export function ownerOf(example: string): string | null {
  const isIt = ({ id }: { id: string }) => id === example;
  const open = Object.values(useDocs.getState().docs).find(
    ({ doc }) => isOwn(doc) && doc.examples.some(isIt),
  );
  if (open) return open.id;
  return holdersIn(useTree.getState().nodes).get(example) ?? null;
}

/** Computed once per tree version, since `ownerOf` runs on every render and keystroke. */
const holders = new WeakMap<object, Map<string, string>>();

function holdersIn(nodes: Record<string, TreeNode>): Map<string, string> {
  let found = holders.get(nodes);
  if (found) return found;
  found = new Map();
  // The original comes first, since the examples of a request following it are its.
  const ordered = Object.values(nodes).toSorted((a, b) => Number(!!a.link) - Number(!!b.link));
  for (const { id, examples } of ordered) {
    for (const one of examples) if (!found.has(one.id)) found.set(one.id, id);
  }
  holders.set(nodes, found);
  return found;
}

/** The item this tab is editing. `null` when the tab edits none. */
export function itemOf({ type, id }: TabData): string | null {
  if (type === 'item') return id;
  return type === EXAMPLE ? ownerOf(id) : null;
}

export const openOf = (tab: TabData): OpenDoc | undefined => docOf(itemOf(tab) ?? '');

export const openOwner = async (example: string): Promise<void> => {
  const owner = ownerOf(example);
  if (owner) await openDoc(owner);
};

export interface OwnedExample {
  request: string;
  example: ExampleDoc;
  /** Position in the request, counted from 0. */
  index: number;
}

export function exampleOf(id: string): OwnedExample | null {
  const request = ownerOf(id);
  const list = examplesIn(docOf(request ?? ''));
  const index = list.findIndex((one) => one.id === id);
  const example = list[index];
  return request && example ? { request, example, index } : null;
}

/** The example with its edited text. `null` when the holding request is not read or it is gone. */
export function useExample(id: string): OwnedExample | null {
  const example = useDocs(() => exampleOf(id)?.example ?? null);
  // Dragging to reorder leaves the examples as they are, only their position differs.
  useDocs(() => exampleOf(id)?.index);
  return example && exampleOf(id);
}

/** Editing an example edits the draft of the request holding it. */
export function editExample(
  id: string,
  change: Partial<ExampleDoc> | ((example: ExampleDoc) => Partial<ExampleDoc>),
): void {
  const request = ownerOf(id);
  if (!request) return;
  editDoc<'request'>(request, ({ examples }) => ({
    examples: examples.map((one) =>
      one.id === id ? { ...one, ...(typeof change === 'function' ? change(one) : change) } : one,
    ),
  }));
}
