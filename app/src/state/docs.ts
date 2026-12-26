import { create } from 'zustand';
import type { Doc, JsonValue, Kind, LinkPart, RequestDoc, Spot } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { blankRequest, type DocOf } from './blank';
import { equal } from './equal';
import { onEngine } from './events';
import { writeLater } from './later';
import { claimChanges, claimTyped, rebase } from './requestParts';
import { nodeOf } from './tree';

/** Một phần tử đang mở để sửa. */
export interface OpenDoc {
  id: string;
  doc: Doc;
  /** Bản trong file. `null` khi request chưa lưu lần nào. */
  saved: { doc: Doc; revision: string } | null;
  /** Nơi request chưa lưu lấy biến và xác thực, cũng là nơi gợi ý khi lưu. */
  parent: string | null;
  dirty: boolean;
  /** File đã đổi hoặc mất trong lúc còn chữ chưa lưu ở đây. */
  outside: 'changed' | 'removed' | null;
  /** Lúc bắt đầu viết, chỉ có ở request chưa lưu. */
  at?: number;
  /** Các phần mà người dùng đã chọn viết riêng, chỉ có ở request theo một bản gốc. */
  kept?: LinkPart[];
}

interface DocsState {
  docs: Record<string, OpenDoc>;
  /** Vì sao không mở được. */
  problems: Record<string, string>;
}

export const useDocs = create<DocsState>(() => ({ docs: {}, problems: {} }));

const SAVE_DELAY = 400;
const loading = new Map<string, Promise<void>>();
const saving = new Set<string>();

export const docOf = (id: string): OpenDoc | undefined => useDocs.getState().docs[id];

export function put(doc: OpenDoc): void {
  useDocs.setState(({ docs, problems: { [doc.id]: _, ...problems } }) => ({
    docs: { ...docs, [doc.id]: doc },
    problems,
  }));
}

/** Bản nháp được giữ qua những lần tắt app, kể cả khi máy tắt đột ngột. */
export function keep(id: string): void {
  writeLater(`draft ${id}`, SAVE_DELAY, () => {
    const open = docOf(id);
    return open && (open.dirty || !open.saved)
      ? call('draft.save', { id, draft: open as unknown as JsonValue })
      : call('draft.remove', { id });
  });
}

export function fillDrafts(drafts: Record<string, JsonValue>): void {
  const docs = Object.values(drafts) as unknown as OpenDoc[];
  useDocs.setState({ docs: Object.fromEntries(docs.map((doc) => [doc.id, doc])), problems: {} });
}

/** Đọc phần tử nếu chưa mở. Gọi nhiều lần cũng chỉ đọc một lần. */
export function openDoc(id: string): Promise<void> {
  const known = loading.get(id);
  if (known || docOf(id)) return known ?? Promise.resolve();
  const work = readDoc(id).finally(() => loading.delete(id));
  loading.set(id, work);
  return work;
}

async function readDoc(id: string): Promise<void> {
  try {
    const { doc, revision } = await call('item.read', { id });
    put({ id, doc, saved: { doc, revision }, parent: null, dirty: false, outside: null });
  } catch (error) {
    useDocs.setState(({ problems }) => ({ problems: { ...problems, [id]: errorMessage(error) } }));
  }
}

/** Chỉ bản đã nằm trong cây mới theo được một bản gốc. */
function unlinked<D extends Partial<RequestDoc>>({ link: _, ...doc }: D): Omit<D, 'link'> {
  return doc;
}

/** Request mới, nằm trong Nháp cho tới khi người dùng lưu. */
export function newRequest(
  request: Partial<RequestDoc> = {},
  parent: string | null = null,
): string {
  const id = crypto.randomUUID();
  const doc: Doc = { kind: 'request', ...blankRequest(unlinked(request)) };
  put({ id, doc, saved: null, parent, dirty: false, outside: null, at: Date.now() });
  keep(id);
  return id;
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
  const doc = claimTyped(open.doc, next, open.saved?.doc, open.kept ?? []);
  put({ ...open, doc, dirty: !equal(doc, open.saved?.doc) });
  keep(id);
}

export type SaveResult = 'saved' | 'conflict' | 'unplaced';

/** `unplaced` là request chưa có chỗ trong cây, nơi gọi phải hỏi người dùng lưu vào đâu. */
export async function saveDoc(id: string, force = false): Promise<SaveResult> {
  const open = docOf(id);
  if (!open) return 'saved';
  if (!open.saved) return 'unplaced';
  saving.add(id);
  try {
    const { doc, saved } = open;
    const params = force ? { id, doc } : { id, doc, revision: saved.revision };
    const { revision } = await call('item.save', params);
    settle(id, doc, revision);
    return 'saved';
  } catch (error) {
    if (!(error instanceof EngineError) || error.code !== 'conflict') throw error;
    const now = docOf(id);
    if (now) put({ ...now, outside: 'changed' });
    return 'conflict';
  } finally {
    saving.delete(id);
  }
}

/** Người dùng có thể đã gõ tiếp trong lúc đang lưu, nên chỉ đổi mốc so sánh. */
function settle(id: string, doc: Doc, revision: string): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, saved: { doc, revision }, dirty: !equal(now.doc, doc), outside: null, kept: [] });
  keep(id);
}

/** Request chưa lưu vừa có chỗ trong cây; tab của nó đổi sang ID mới. */
export async function placeDoc(id: string, place: Spot, name: string): Promise<string> {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') throw new Error(t('Request này không còn mở'));
  const doc: Doc = { ...unlinked(open.doc), name };
  const created = await call('item.create', { doc, place });
  await openDoc(created.id);
  forgetDoc(id);
  return created.id;
}

/** Bỏ mọi thay đổi, quay về bản trong file. */
export async function revertDoc(id: string): Promise<void> {
  if (!docOf(id)?.saved) return forgetDoc(id);
  await readDoc(id);
  keep(id);
}

export function forgetDoc(id: string): void {
  useDocs.setState(({ docs: { [id]: _, ...docs } }) => ({ docs }));
  keep(id);
}

/** Đổi tên ngoài cây cũng phải đổi trong tab đang mở, mà không mất chữ chưa lưu. */
export async function renameItem(id: string, name: string): Promise<void> {
  saving.add(id);
  try {
    const { revision } = await call('item.rename', { id, name });
    const open = docOf(id);
    if (!open?.saved) return;
    const named = (doc: Doc) => claimChanges(doc, { ...doc, name } as Doc);
    put({ ...open, doc: named(open.doc), saved: { doc: named(open.saved.doc), revision } });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/**
 * Sửa một phần tử ngay trong file mà không cần mở nó, ví dụ xếp lại các mẫu từ trong cây. Nếu nó
 * đang mở thì tab đổi theo, còn chữ chưa lưu ở phần khác vẫn chưa lưu.
 */
export async function amendItem<K extends Kind>(
  id: string,
  change: (doc: DocOf<K>) => DocOf<K>,
): Promise<void> {
  const amend = (doc: Doc) => claimChanges(doc, change(doc as DocOf<K>) as Doc);
  saving.add(id);
  try {
    const old = await call('item.read', { id });
    const doc = amend(old.doc);
    const { revision } = await call('item.save', { id, doc, revision: old.revision });
    const open = docOf(id);
    // File đã khác với lúc mở tab: để yên cho lần so với file báo người dùng.
    if (open?.saved?.revision !== old.revision) return;
    const now = amend(open.doc);
    put({ ...open, doc: now, saved: { doc, revision }, dirty: !equal(now, doc) });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/** So những phần tử đang mở với file của chúng. */
async function follow(ids: string[]): Promise<void> {
  for (const id of ids) {
    if (!docOf(id)?.saved || saving.has(id)) continue;
    try {
      meet(id, await call('item.read', { id }));
    } catch (error) {
      if (error instanceof EngineError && error.code === 'notFound') lose(id);
    }
  }
}

function meet(id: string, fresh: { doc: Doc; revision: string }): void {
  const now = docOf(id);
  if (!now?.saved) return;
  if (now.saved.revision === fresh.revision) {
    // File từng đổi hoặc mất, rồi lại về đúng bản cũ, ví dụ sau khi hoàn tác việc xóa.
    if (now.outside) put({ ...now, outside: null });
    return;
  }
  const doc =
    now.dirty && !equal(now.doc, fresh.doc) ? rebase(now.doc, now.saved.doc, fresh.doc) : fresh.doc;
  if (!doc) {
    put({ ...now, outside: 'changed' });
    return;
  }
  put({ ...now, doc, saved: fresh, dirty: !equal(doc, fresh.doc), outside: null });
  keep(id);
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
/** File có thể đã đổi trong lúc app tắt, hoặc trong lúc mất liên lạc với phần ruột. */
export const checkDrafts = (): Promise<void> => follow(Object.keys(useDocs.getState().docs));
onEngine('resync', () => void checkDrafts());

/** File đã mất nhưng người dùng muốn giữ chữ đang sửa: tab thành request chưa lưu. */
export function detachDoc(id: string): void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return;
  const parent = nodeOf(open.parent) ? open.parent : null;
  const doc: Doc = unlinked(open.doc);
  put({ ...open, doc, saved: null, parent, dirty: true, outside: null, at: Date.now() });
  keep(id);
}

export function useDoc<K extends Kind>(id: string): DocOf<K> | undefined {
  return useDocs((state) => state.docs[id]?.doc as DocOf<K> | undefined);
}
