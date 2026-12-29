import type { LinkDoc, LinkPart, RequestDoc, TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { docOf, editDoc, type OpenDoc, openDoc, rewrite, useDocs } from './docs';
import { addOwn, dropOwn, partsBetween, withParts } from './requestParts';
import { nodeOf, useTree } from './tree';

/** A different name or extra examples on this copy are its own business, so no question. */
const NEVER_ASKED: LinkPart[] = ['name', 'examples'];

const linkOf = (open: OpenDoc | undefined): LinkDoc | null =>
  (open?.doc.kind === 'request' && open.doc.link) || null;

/** Parts following the original that the user just edited without choosing where. */
export function undecidedParts(open: OpenDoc | undefined): LinkPart[] {
  const link = linkOf(open);
  if (!link || !open?.saved) return [];
  const settled = [...NEVER_ASKED, ...(open.kept ?? [])];
  const before = open.saved.doc.kind === 'request' ? open.saved.doc.link?.own : [];
  return link.own.filter((part) => !settled.includes(part) && !before?.includes(part));
}

export interface Linked {
  own: LinkPart[];
  undecided: LinkPart[];
  /** Empty when the original is no longer in the workspace. */
  origin: TreeNode | null;
  /** The number of requests following the same original. */
  copies: number;
}

/** `null` when this request follows nobody. */
export function useLinked(id: string): Linked | null {
  const open = useDocs(({ docs }) => docs[id]);
  const nodes = useTree((state) => state.nodes);
  const link = linkOf(open);
  if (!link) return null;
  const isLost = nodes[id]?.link?.lost ?? false;
  return {
    own: link.own,
    undecided: undecidedParts(open),
    origin: (!isLost && nodes[link.to]) || null,
    copies: Object.values(nodes).filter((node) => node.link?.to === link.to).length,
  };
}

/** From now these parts are written separately, even while the text matches the original. */
export function writeHere(id: string, parts: LinkPart[]): void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request' || !open.doc.link) return;
  const link = addOwn(open.doc.link, parts);
  replaceRequest(open, { ...open.doc, link }, [...(open.kept ?? []), ...parts]);
}

const replaceRequest = (open: OpenDoc, doc: RequestDoc, kept: LinkPart[]): void =>
  rewrite({ ...open, doc: { ...doc, kind: 'request' }, kept });

/** Drops the separate parts and takes the original's again. Returns the reverse function. */
export async function followAgain(id: string, parts: LinkPart[]): Promise<() => void> {
  const link = linkOf(docOf(id));
  const origin = link && (await call('item.read', { id: link.to })).doc;
  const open = docOf(id);
  if (origin?.kind !== 'request' || open?.doc.kind !== 'request' || !open.doc.link) return () => {};
  const { doc: old, kept = [] } = open;
  const doc = { ...withParts(old, origin, parts), link: dropOwn(open.doc.link, parts) };
  const isGone = (part: LinkPart) => parts.includes(part);
  replaceRequest(
    open,
    doc,
    kept.filter((part) => !isGone(part)),
  );
  return () => {
    const now = docOf(id);
    if (now?.doc.kind !== 'request' || !now.doc.link) return;
    const link = addOwn(now.doc.link, parts);
    const back = { ...withParts(now.doc, old, parts), link };
    replaceRequest(now, back, [...(now.kept ?? []), ...kept.filter(isGone)]);
  };
}

/**
 * Moves what was just edited to the original and puts that part here back. The original is not saved, for the
 * user to review before every other copy changes. `false` when the original already has other unsaved text
 * there.
 */
export async function editOrigin(id: string, parts: LinkPart[]): Promise<boolean> {
  const link = linkOf(docOf(id));
  if (!link) return false;
  await openDoc(link.to);
  const open = docOf(id);
  const origin = docOf(link.to);
  if (open?.doc.kind !== 'request' || open.saved?.doc.kind !== 'request' || !open.doc.link) {
    return false;
  }
  if (origin?.doc.kind !== 'request' || origin.saved?.doc.kind !== 'request') return false;
  const { doc } = open;
  const taken = partsBetween(origin.saved.doc, origin.doc);
  if (parts.some((part) => taken.includes(part))) return false;
  editDoc<'request'>(link.to, (now) => withParts(now, doc, parts));
  const back = withParts(doc, open.saved.doc, parts);
  replaceRequest(open, { ...back, link: dropOwn(open.doc.link, parts) }, open.kept ?? []);
  return true;
}

/** This request follows `target`, directly or through intermediates. */
export function follows(id: string, target: string): boolean {
  const seen = new Set<string>();
  for (let at: string | undefined = id; at && !seen.has(at); at = nodeOf(at)?.link?.to) {
    if (at === target) return true;
    seen.add(at);
  }
  return false;
}
