import { create } from 'zustand';
import type {
  Doc,
  EditedDoc,
  JsonValue,
  Kind,
  LinkPart,
  RequestDoc,
  SetValue,
  Spot,
} from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { blankRequest, type DocOf } from './blank';
import { equal } from './equal';
import { onEngine } from './events';
import { inTurn, mustBeHere } from './inTurn';
import { isWaiting, writeLater } from './later';
import { WINDOW } from './own';
import { claimChanges, claimTyped, onlyOriginChanged, renewExamples } from './requestParts';
import { mayWrite } from './saveGuards';
import { isItem, nameOf, nodeOf } from './tree';

/** An item open for editing. */
export interface OpenDoc {
  id: string;
  doc: Doc;
  /** The file version. `null` for a never-saved request. */
  saved: { doc: Doc; revision: string } | null;
  /** Where an unsaved request takes variables and authorization, also suggested when saving. */
  parent: string | null;
  dirty: boolean;
  /** The file changed or vanished while there is unsaved text here. */
  outside: 'changed' | 'removed' | null;
  /** When writing started, only on unsaved requests. */
  at?: number;
  /** Opened from history and untouched, so discarding loses nothing. */
  copied?: boolean;
  /** The blank version at creation. A request compares with a blank one and need not keep it. */
  blank?: Doc;
  /** Parts the user chose to write separately, only on linked requests. */
  kept?: LinkPart[];
}

interface DocsState {
  docs: Record<string, OpenDoc>;
  /** Why it cannot be opened. */
  problems: Record<string, string>;
}

export const useDocs = create<DocsState>(() => ({ docs: {}, problems: {} }));

const SAVE_DELAY = 400;
const loading = new Map<string, Promise<void>>();
const saving = new Set<string>();
/** The number of multi-file changes running, and items waiting for them. */
let together = 0;
const waiting = new Set<string>();
/** Items whose shown text was typed in this window. */
const typedHere = new Set<string>();

export const docOf = (id: string): OpenDoc | undefined => useDocs.getState().docs[id];

function put(doc: OpenDoc): void {
  useDocs.setState(({ docs, problems: { [doc.id]: _, ...problems } }) => ({
    docs: { ...docs, [doc.id]: doc },
    problems,
  }));
}

const draftKey = (id: string) => `draft ${id}`;

/** Drafts survive closing the app, even on sudden power loss. */
function keep(id: string): void {
  writeLater(draftKey(id), SAVE_DELAY, () => {
    const open = docOf(id);
    return open && (open.dirty || !open.saved)
      ? call('draft.save', { id, draft: open as unknown as JsonValue, window: WINDOW })
      : call('draft.remove', { id, window: WINDOW });
  });
}

/** This text was typed in another window, so autosave is that window's too. */
export const isTypedElsewhere = (id: string): boolean => !typedHere.has(id);

/**
 * Another window just wrote or discarded a draft. Returns `gone` when the unsaved request was discarded
 * there, so the caller closes its tab.
 */
export async function followDraft(id: string): Promise<'gone' | undefined> {
  if (isWaiting(draftKey(id))) return;
  const isHere = whileHere();
  const draft = (await call('draft.read', { id })) as unknown as OpenDoc | null;
  // The user may have typed more here, or switched workspaces, while waiting.
  if (isWaiting(draftKey(id)) || !isHere()) return;
  if (draft) {
    typedHere.delete(id);
    put(draft);
    return;
  }
  const mine = docOf(id);
  if (!mine || (mine.saved && !mine.dirty)) return;
  // Another window cannot discard text typed here.
  if (typedHere.has(id)) keep(id);
  else if (mine.saved) await readDoc(id);
  else return 'gone';
}

export function fillDrafts(drafts: Record<string, JsonValue>): void {
  const docs = Object.values(drafts) as unknown as OpenDoc[];
  typedHere.clear();
  loading.clear();
  useDocs.setState({ docs: Object.fromEntries(docs.map((doc) => [doc.id, doc])), problems: {} });
}

/** Reads the item if not open. Calling repeatedly reads once. */
export function openDoc(id: string): Promise<void> {
  const known = loading.get(id);
  if (known || docOf(id)) return known ?? Promise.resolve();
  const work = readDoc(id).finally(() => {
    if (loading.get(id) === work) loading.delete(id);
  });
  loading.set(id, work);
  return work;
}

async function readDoc(id: string): Promise<void> {
  const isHere = whileHere();
  try {
    const { doc, revision } = await call('item.read', { id });
    if (!isHere()) return;
    put({ id, doc, saved: { doc, revision }, parent: null, dirty: false, outside: null });
  } catch (error) {
    if (!isHere()) return;
    useDocs.setState(({ problems }) => ({ problems: { ...problems, [id]: errorMessage(error) } }));
  }
}

/** Only a version in the tree can follow an original. */
function unlinked<D extends Partial<RequestDoc>>({ link: _, ...doc }: D): Omit<D, 'link'> {
  return doc;
}

export interface DraftOptions {
  /** Xem `OpenDoc.copied`. */
  copied?: boolean;
  /** `doc` is still blank, so closing the tab without typing discards it. */
  blank?: boolean;
}

/** An item with no place in the tree yet, kept in Drafts until the user saves. */
export function addDraft(
  doc: Doc,
  parent: string | null = null,
  { copied = false, blank = false }: DraftOptions = {},
): string {
  const id = crypto.randomUUID();
  const draft: OpenDoc = {
    id,
    doc,
    saved: null,
    parent,
    dirty: false,
    outside: null,
    at: Date.now(),
    ...(copied && { copied }),
    ...(blank && { blank: doc }),
  };
  typedHere.add(id);
  put(draft);
  keep(id);
  return id;
}

export function newRequest(
  request: Partial<RequestDoc> = {},
  parent: string | null = null,
  options?: DraftOptions,
): string {
  const doc: Doc = { kind: 'request', ...blankRequest(unlinked(renewExamples(request))) };
  return addDraft(doc, parent, options);
}

export function editDoc<K extends Kind>(
  id: string,
  change: Partial<DocOf<K>> | ((doc: DocOf<K>) => Partial<DocOf<K>>),
): void {
  const open = docOf(id);
  if (!open) return;
  const patch = typeof change === 'function' ? change(open.doc as DocOf<K>) : change;
  const next = { ...open.doc, ...patch } as Doc;
  if (equal(next, open.doc)) return;
  rewrite({ ...open, doc: claimTyped(open.doc, next, open.saved?.doc, open.kept ?? []) });
}

/** Replaces the whole edited version with the one the user just chose in this window. */
export function rewrite({ copied: _, ...open }: OpenDoc): void {
  typedHere.add(open.id);
  put({ ...open, dirty: !equal(open.doc, open.saved?.doc) });
  keep(open.id);
}

/** Changes where an unsaved request takes variables and authorization. A saved one's place is in the tree. */
export function moveDraft(id: string, parent: string | null): void {
  const open = docOf(id);
  if (open && !open.saved && open.parent !== parent) rewrite({ ...open, parent });
}

/**
 * `unplaced` is a request with no place in the tree; the caller asks where to save. `left` means the user
 * moved to another workspace before saving finished, their text still in the old one's draft. `blocked` means
 * the edit may not be written to file yet, the text still in the draft.
 */
export type SaveResult = 'saved' | 'conflict' | 'unplaced' | 'left' | 'blocked';

export function saveDoc(id: string): Promise<SaveResult> {
  const isHere = whileHere();
  return inTurn(id, () => saveNow(id, isHere)).catch((error) => {
    if (!isHere()) return 'left';
    throw error;
  });
}

async function saveNow(id: string, isHere: () => boolean): Promise<SaveResult> {
  const open = docOf(id);
  if (!open) return 'saved';
  if (!open.saved) return 'unplaced';
  saving.add(id);
  try {
    const { doc, saved } = open;
    if (!(await mayWrite(id, doc))) return 'blocked';
    const { revision } = await call('item.save', { id, doc, revision: saved.revision });
    if (isHere()) settle(id, doc, revision);
    return 'saved';
  } catch (error) {
    if (!(error instanceof EngineError) || error.code !== 'conflict') throw error;
    if (isHere() && (await joinDoc(id))) return await saveNow(id, isHere);
    return isHere() ? 'conflict' : 'left';
  } finally {
    saving.delete(id);
  }
}

/** The user may have typed more while saving, so only the comparison point changes. */
function settle(id: string, doc: Doc, revision: string): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, saved: { doc, revision }, dirty: !equal(now.doc, doc), outside: null, kept: [] });
  keep(id);
}

/**
 * Merges the file's new version into the edited text. `false` when both edited one place and the user must
 * choose.
 */
async function joinDoc(id: string): Promise<boolean> {
  const isHere = whileHere();
  for (;;) {
    const open = docOf(id);
    if (!open?.saved) return true;
    const params = { id, base: open.saved.doc, mine: open.doc };
    const { doc, conflicts, theirs, revision } = await call('item.reconcile', params);
    if (!isHere()) return false;
    const now = docOf(id);
    // Just typed more, or just saved, so merge again from the newest version.
    if (now && (now.doc !== open.doc || now.saved !== open.saved)) continue;
    if (!now) return true;
    if (conflicts.length) {
      put({ ...now, outside: 'changed' });
      return false;
    }
    const isJoined = !equal(doc, theirs) && !equal(doc, now.doc);
    if (isJoined && !onlyOriginChanged(open.saved.doc, theirs)) {
      toast(
        t("Merged the file's new version into “{name}”", { name: nameOf({ id, name: doc.name }) }),
        {
          description: t(
            'The file was just changed outside the app, but not in the parts you are editing.',
          ),
        },
      );
    }
    settleDoc(id, doc, { doc: theirs, revision });
    return true;
  }
}

/** Sets the edited and file versions, after deciding what to keep from each. */
export function settleDoc(id: string, doc: Doc, saved: { doc: Doc; revision: string }): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, doc, saved, dirty: !equal(doc, saved.doc), outside: null });
  keep(id);
}

export const blockedSave = (): string =>
  t(
    'Not written to the file because a secret is still in plain text. Resolve it in the notice in the editor, then save again.',
  );

/** An unsaved item just got a place in the tree; its tab moves to the new ID. */
export async function placeDoc(id: string, place: Spot, name: string): Promise<string> {
  const open = docOf(id);
  if (!open || !isItem(open.doc.kind)) throw new Error(t('This item is no longer open'));
  // The saved one remains; this adds another.
  const own = open.saved && open.doc.kind === 'request' ? renewExamples(open.doc) : open.doc;
  const doc: Doc = own.kind === 'request' ? { ...unlinked(own), name } : { ...own, name };
  if (!(await mayWrite(id, doc))) throw new Error(blockedSave());
  const created = await call('item.create', { doc, place });
  // Sends before saving still belong to this request. On failure only the path back from the request is lost;
  // general history has them.
  if (!open.saved) await call('history.adopt', { from: id, to: created.id }).catch(() => {});
  await openDoc(created.id);
  forgetDoc(id);
  return created.id;
}

/** Discards every change, back to the file version. */
export async function revertDoc(id: string): Promise<void> {
  if (!docOf(id)?.saved) return forgetDoc(id);
  await readDoc(id);
  keep(id);
}

export function forgetDoc(id: string): void {
  useDocs.setState(({ docs: { [id]: _, ...docs } }) => ({ docs }));
  keep(id);
}

/** Renaming from the tree must also rename in the open tab without losing unsaved text. */
export const renameItem = (id: string, name: string): Promise<void> =>
  inTurn(id, (isHere) => renameFile(id, name, isHere));

async function renameFile(id: string, name: string, isHere: () => boolean): Promise<void> {
  saving.add(id);
  try {
    const { revision } = await call('item.rename', { id, name });
    const open = docOf(id);
    if (!open?.saved || !isHere()) return;
    const named = (doc: Doc) => claimChanges(doc, { ...doc, name } as Doc);
    put({ ...open, doc: named(open.doc), saved: { doc: named(open.saved.doc), revision } });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/**
 * Stores a value usable at once as `{{name}}`. A secret variable must have its name in the file, so if its
 * holder is half edited the row goes into the edit too, without a conflict.
 */
export const keepValue = (value: SetValue): Promise<void> =>
  inTurn(value.scope, (isHere) => keepInFile(value, isHere));

async function keepInFile(value: SetValue, isHere: () => boolean): Promise<void> {
  const { scope, name } = value;
  saving.add(scope);
  try {
    await call('variables.keep', value);
    if (!isHere()) return;
    const fresh = await call('item.read', { id: scope });
    const open = docOf(scope);
    if (!open?.saved || open.outside || !isHere()) return;
    if (fresh.revision === open.saved.revision) return;
    const doc = open.dirty ? withVariable(open.doc, fresh.doc, name) : fresh.doc;
    put({
      ...open,
      doc,
      saved: { doc: fresh.doc, revision: fresh.revision },
      dirty: !equal(doc, fresh.doc),
    });
    keep(scope);
  } finally {
    saving.delete(scope);
  }
}

function withVariable(doc: Doc, from: Doc, name: string): Doc {
  if (!('variables' in doc && 'variables' in from)) return doc;
  const added = from.variables.findLast((one) => one.name === name && one.enabled);
  if (!added) return doc;
  const place = doc.variables.findLastIndex((one) => one.name === name);
  const variables = place < 0 ? [...doc.variables, added] : doc.variables.with(place, added);
  return { ...doc, variables };
}

/**
 * Edits an item right in the file without opening it, for example reordering a request's examples from the
 * tree. If open, the tab follows, unsaved text elsewhere staying unsaved.
 */
export function amendItem<K extends Kind>(
  id: string,
  change: (doc: DocOf<K>) => DocOf<K>,
): Promise<void> {
  const amend = (doc: Doc) => claimChanges(doc, change(doc as DocOf<K>) as Doc);
  return inTurn(id, (isHere) => amendFile(id, amend, isHere));
}

async function amendFile(
  id: string,
  amend: (doc: Doc) => Doc,
  isHere: () => boolean,
): Promise<void> {
  saving.add(id);
  try {
    const old = await call('item.read', { id });
    mustBeHere(isHere);
    const doc = amend(old.doc);
    if (!(await mayWrite(id, doc, old.doc))) {
      throw new Error(
        t(
          'This holds a secret in plain text, and the workspace blocks writing those to files. Change the level on the Exposed secrets page',
        ),
      );
    }
    const { revision } = await call('item.save', { id, doc, revision: old.revision });
    const open = docOf(id);
    // The file differs from when the tab opened: leave it for the file comparison to tell the user.
    if (!isHere() || open?.saved?.revision !== old.revision) return;
    const now = amend(open.doc);
    put({ ...open, doc: now, saved: { doc, revision }, dirty: !equal(now, doc) });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/** Every edited version differing from file, so the engine acts on what the user sees. */
export function editedDocs(): EditedDoc[] {
  return Object.values(useDocs.getState().docs)
    .filter(({ dirty, saved }) => dirty || !saved)
    .map(({ id, doc, parent }) => ({ id, doc, ...(parent ? { parent } : {}) }));
}

/** An item the engine just changed, in the file or in the edit. */
export interface Changed {
  id: string;
  draft: Doc | null;
  saved: { doc: Doc; revision: string } | null;
}

/**
 * Lets the engine change many items in one action, unsaved ones included, then puts results into open tabs.
 * Text typed meanwhile merges with the new version as for an outside file change.
 */
export async function changeTogether<T>(
  work: (drafts: EditedDoc[]) => Promise<{ result: T; items: Changed[] }>,
): Promise<T> {
  const isHere = whileHere();
  const before = useDocs.getState().docs;
  together++;
  try {
    const { result, items } = await work(editedDocs());
    if (isHere()) for (const item of items) land(item, before[item.id]);
    return result;
  } finally {
    together--;
    const late = [...waiting];
    waiting.clear();
    void follow(late);
  }
}

function land({ id, draft, saved }: Changed, before: OpenDoc | undefined): void {
  const now = docOf(id);
  if (!now || now.doc !== before?.doc || now.saved !== before.saved) return;
  const file = saved ?? now.saved;
  const doc = draft ?? (now.dirty ? now.doc : (file?.doc ?? now.doc));
  put({ ...now, doc, saved: file, dirty: file !== null && !equal(doc, file.doc) });
  keep(id);
}

/** Compares open items with their files. */
async function follow(ids: string[]): Promise<void> {
  const isHere = whileHere();
  for (const id of ids) {
    if (!isHere()) return;
    if (together) {
      waiting.add(id);
      continue;
    }
    const failed = Boolean(useDocs.getState().problems[id]);
    if (failed && !docOf(id)) await readDoc(id);
    if (!isHere()) return;
    if (!docOf(id)?.saved || saving.has(id)) continue;
    try {
      const fresh = await call('item.read', { id });
      if (isHere()) await meet(id, fresh);
    } catch (error) {
      if (!isHere()) return;
      if (!(error instanceof EngineError)) continue;
      if (error.code === 'notFound') lose(id);
      // With nothing unsaved, show at once where the file is broken.
      else if (error.code === 'refused' && !docOf(id)?.dirty) await readDoc(id);
    }
  }
}

async function meet(id: string, { doc, revision }: { doc: Doc; revision: string }): Promise<void> {
  const now = docOf(id);
  if (!now?.saved) return;
  const isNew = now.saved.revision !== revision;
  if (isNew && now.dirty && !equal(now.doc, doc)) await joinDoc(id);
  else if (isNew) settleDoc(id, doc, { doc, revision });
  // A broken or lost file returning to its old version, for example after undoing a delete.
  else if (now.outside || useDocs.getState().problems[id]) put({ ...now, outside: null });
}

function lose(id: string): void {
  const open = docOf(id);
  if (open?.dirty) put({ ...open, outside: 'removed' });
  else if (open) forgetDoc(id);
}

onEngine('itemsChanged', ({ added, changed, removed }) => {
  removed.forEach(lose);
  void follow([...added, ...changed]);
});
/** Compares an item with its file again, when the edit was just restored from memory. */
export const followFile = (id: string): Promise<void> => follow([id]);

/** The file may have changed while the app was closed, or while the engine connection was lost. */
export const checkDrafts = (): Promise<void> => follow(Object.keys(useDocs.getState().docs));
onEngine('resync', () => void checkDrafts());

/** The file is gone but the user wants to keep the edited text: the tab becomes an unsaved item. */
export function detachDoc(id: string): void {
  const open = docOf(id);
  if (!open || !isItem(open.doc.kind)) return;
  const parent = nodeOf(open.parent) ? open.parent : null;
  const doc: Doc = open.doc.kind === 'request' ? unlinked(open.doc) : open.doc;
  rewrite({ ...open, doc, saved: null, parent, outside: null, at: Date.now() });
}

export function useDoc<K extends Kind>(id: string): DocOf<K> | undefined {
  return useDocs((state) => state.docs[id]?.doc as DocOf<K> | undefined);
}
