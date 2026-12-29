import { useMemo } from 'react';
import type { Doc, Kind, RequestDoc, TreeNode } from '@/engine/api';
import { blankRequest, isUnnamed, newNameOf } from './blank';
import { docOf, type OpenDoc, useDocs } from './docs';
import { equal } from './equal';

/** An item with no place in the tree yet. It is kept automatically, so closing the tab loses nothing. */
export const isDraft = (open: OpenDoc | undefined): open is OpenDoc => open?.saved === null;

const emptyRequest = (): Doc => ({ kind: 'request', ...blankRequest() });

/** Nobody typed anything, so closing the tab discards it. */
export const isUntouched = ({ doc, copied = false, blank }: OpenDoc): boolean =>
  copied || (isUnnamed(doc.name) && equal(doc, { ...(blank ?? emptyRequest()), name: doc.name }));

/** An item in the tree with text not yet written to file. Closing without saving loses it. */
export const hasUnsaved = (open: OpenDoc | undefined): boolean =>
  open?.dirty === true && open.saved !== null;

/** Has text the user must come back to: a draft, or a half-edited item. */
export const isUnfinished = (open: OpenDoc): boolean =>
  isDraft(open) ? !isUntouched(open) : hasUnsaved(open);

/** The name shown to users everywhere: tabs, page headers and dialogs. */
export const shownName = ({ doc, saved }: OpenDoc): string =>
  'url' in doc && !saved ? suggestName(doc) : doc.name;

/** An unnamed item takes its name from the URL path. */
export function suggestName({ name, url }: Pick<RequestDoc, 'name' | 'url'>): string {
  const unnamed = newNameOf(name);
  if (!unnamed) return name;
  const address = url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
  const slash = address.indexOf('/');
  const path = slash < 0 ? '' : address.slice(slash).replace(/\/+$/, '');
  return path || address || unnamed();
}

/** A number, code or variable says nothing alone, so include the segment before it. */
const VAGUE = /^(\d+|:\w+|\{\{[^{}]*\}\}|[0-9a-f-]{8,}|(?=[\w-]*\d)(?=[\w-]*[a-z])[\w-]{10,})$/i;

/**
 * The end of the address, for tabs of unnamed requests: tabs of one API differ only there. Empty with no
 * address.
 */
export function tailName(url: string): string {
  const address = url
    .trim()
    .replace(/^[a-z][\w+.-]*:\/\//i, '')
    .replace(/[?#].*$/, '')
    .replace(/\/+$/, '');
  const [host = '', ...path] = address.split('/');
  const last = path.at(-1);
  if (last === undefined) return host;
  return VAGUE.test(last) && path.length > 1 ? path.slice(-2).join('/') : last;
}

type Shown = Pick<TreeNode, 'id' | 'name' | 'method' | 'url' | 'tags' | 'examples'> & {
  kind: Kind;
};

function describe(docs: Record<string, OpenDoc>): string {
  const drafts = Object.values(docs)
    .filter((open) => isDraft(open) && !isUntouched(open))
    .toSorted((a, b) => (b.at ?? 0) - (a.at ?? 0));
  const shown = drafts.map((open): Shown => {
    const { kind } = open.doc;
    const { method = null, url = '', tags = [], examples = [] } = open.doc as Partial<RequestDoc>;
    return {
      id: open.id,
      kind,
      name: shownName(open),
      method,
      url,
      tags,
      examples: examples.map(({ id, name, response, baseline }) => ({
        id,
        name,
        status: response.status,
        baseline,
      })),
    };
  });
  return JSON.stringify(shown);
}

/** Every draft with text, newest first, as a drawable tree. */
export function useDrafts(): TreeNode[] {
  // Every keystroke changes the open items, while the tree only needs redrawing when what it shows changes.
  const shown = useDocs(({ docs }) => describe(docs));
  return useMemo(() => {
    const rest = { parent: null, children: [], revision: '' };
    const none = { status: null, color: null, problem: null };
    return (JSON.parse(shown) as Shown[]).map((draft) => ({ ...draft, ...rest, ...none }));
  }, [shown]);
}

/** Changes when an item with unsaved text is added or removed. */
export function useUnsaved(): Set<string> {
  const ids = useDocs(({ docs }) =>
    Object.values(docs)
      .filter(hasUnsaved)
      .map(({ id }) => id)
      .join(' '),
  );
  return useMemo(() => new Set(ids.split(' ').filter(Boolean)), [ids]);
}

export const draftOf = (id: string): OpenDoc | undefined => {
  const open = docOf(id);
  return isDraft(open) ? open : undefined;
};
