import type { Doc, Kind, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { contributions, itemKindOf } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { docOf, type OpenDoc, rewrite } from '@/state/docs';
import { newDraft } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import type { CommonDoc } from '../parts/common';
import { undoable } from '../parts/undo';

type From = (request: RequestDoc) => Doc;

/** Switches a request to another kind, at the end of the method menu. */
export function otherKinds(id: string): MenuEntry[] {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return [];
  const entries = contributions('itemKinds').flatMap(({ kind, from, title }) => {
    if (!from) return [];
    const name = title();
    const label = open.saved ? t('New {name} from this request', { name }) : name;
    return { label, onSelect: () => turnInto(id, kind) };
  });
  return entries.length ? ['-', { heading: t('Other kinds') }, ...entries] : [];
}

/**
 * Switches the open request to another kind. A request with a file does not switch in place, since what the
 * other kind lacks would be lost: it opens a draft beside it.
 */
export function turnInto(id: string, kind: Kind): void {
  const open = docOf(id);
  const { from, title } = itemKindOf(kind) ?? {};
  if (open?.doc.kind !== 'request' || !from) return;
  if (open.saved) beside(open, from(open.doc));
  else change(id, from, title?.() ?? '');
}

function beside({ id }: OpenDoc, doc: Doc): void {
  newDraft(doc, nodeOf(id)?.parent ?? null, { after: { type: 'item', id } });
}

function change(id: string, from: From, name: string): void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return;
  const before = open.doc;
  // An empty request switched to another kind stays an empty draft, so closing it asks nothing.
  rewrite({ ...open, doc: from(before), blank: from(blankRequest()) });
  undoable(t('Changed to {name}', { name }), () => {
    const now = docOf(id);
    if (!now) return;
    // Address, headers… typed after switching are still kept.
    const current = now.doc as Partial<CommonDoc> & { metadata?: CommonDoc['headers'] };
    const { url, params, pathParams, auth, description, tags, metadata } = current;
    const headers = current.headers ?? metadata;
    const typed = Object.fromEntries(
      Object.entries({
        name: now.doc.name,
        url,
        params,
        pathParams,
        headers,
        auth,
        description,
        tags,
        // If the other kind lacks a part, keep the old request's.
      }).filter(([, value]) => value !== undefined),
    );
    const { blank: _, ...rest } = now;
    rewrite({
      ...rest,
      ...(open.blank && { blank: open.blank }),
      doc: { ...before, ...typed } as Doc,
    });
  });
}
