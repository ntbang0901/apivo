import type { RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc, moveDraft } from '@/state/docs';
import { equal } from '@/state/equal';
import { toast } from '@/ui/toast';

const ADDRESS = ['method', 'url', 'params', 'pathParams'] as const;
/** Name, scripts and docs belong to the open request, so they are never replaced. */
const EVERYTHING = [...ADDRESS, 'headers', 'auth', 'body', 'settings'] as const;

type Key = keyof RequestDoc;

/** A request nobody composed. Name and method do not count, being no content to lose yet. */
export function isBlank(doc: RequestDoc, ignored: readonly Key[] = []): boolean {
  const blank = blankRequest({ name: doc.name, method: doc.method });
  return (Object.keys(blank) as Key[]).every(
    (key) => ignored.includes(key) || equal(doc[key], blank[key]),
  );
}

/** Like `isBlank`, but the user already typed part of an address. */
export const hasOnlyAddress = (doc: RequestDoc): boolean => isBlank(doc, ADDRESS);

interface Fill {
  before: Partial<RequestDoc>;
  after: Partial<RequestDoc>;
  parent: string | null;
}

const fills = new Map<string, Fill>();

function take(doc: RequestDoc, keys: readonly Key[]): Partial<RequestDoc> {
  return Object.fromEntries(keys.map((key) => [key, doc[key]]));
}

/** Replaces only method, address and params. Returns how to undo. */
export const fillAddress = (id: string, doc: RequestDoc) => fill(id, doc, ADDRESS);

/** Replaces everything deciding how the request is sent. Returns how to undo. */
export const fillEverything = (id: string, doc: RequestDoc) => fill(id, doc, EVERYTHING);

function fill(id: string, doc: RequestDoc, keys: readonly Key[]): () => void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return () => {};
  const step = { before: take(open.doc, keys), after: take(doc, keys), parent: open.parent };
  fills.set(id, step);
  editDoc<'request'>(id, step.after);
  return () => undo(id, step);
}

function undo(id: string, { before, parent }: Fill): void {
  fills.delete(id);
  if (!docOf(id)) {
    toast(t("This request was closed or just saved, so this can't be undone"), { kind: 'warn' });
    return;
  }
  editDoc<'request'>(id, before);
  moveDraft(id, parent);
}

/** Undoes the latest fill, unless the user edited since. Returns `false` when it did nothing. */
export function undoFill(id: string): boolean {
  const step = fills.get(id);
  const doc = docOf(id)?.doc;
  if (!step || doc?.kind !== 'request') return false;
  if (!equal(take(doc, Object.keys(step.after) as Key[]), step.after)) return false;
  undo(id, step);
  return true;
}
