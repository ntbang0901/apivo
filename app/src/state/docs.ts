import { create } from 'zustand';
import type { Doc, JsonValue, Kind, RequestDoc } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { blankRequest, type DocOf } from './blank';
import { equal } from './equal';
import { onEngine } from './events';
import { writeLater } from './later';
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
  /** File đã đổi hoặc mất từ bên ngoài trong lúc còn chữ chưa lưu ở đây. */
  outside: 'changed' | 'removed' | null;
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

function put(doc: OpenDoc): void {
  useDocs.setState(({ docs, problems: { [doc.id]: _, ...problems } }) => ({
    docs: { ...docs, [doc.id]: doc },
    problems,
  }));
}

/** Bản nháp được giữ qua những lần tắt app, kể cả khi máy tắt đột ngột. */
function keep(id: string): void {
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

/** Request mới, chỉ nằm trong tab cho tới khi người dùng lưu. */
export function newRequest(
  request: Partial<RequestDoc> = {},
  parent: string | null = null,
): string {
  const id = crypto.randomUUID();
  const doc: Doc = { kind: 'request', ...blankRequest(request) };
  put({ id, doc, saved: null, parent, dirty: false, outside: null });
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
  const doc = { ...open.doc, ...patch } as Doc;
  if (equal(doc, open.doc)) return;
  put({ ...open, doc, dirty: !equal(doc, open.saved?.doc) });
  keep(id);
}

export type SaveResult = 'saved' | 'conflict' | 'unplaced';

/** `unplaced` là request chưa có chỗ trong cây, nơi gọi phải hỏi người dùng lưu vào đâu. */
export async function saveDoc(id: string): Promise<SaveResult> {
  const open = docOf(id);
  if (!open) return 'saved';
  if (!open.saved) return 'unplaced';
  saving.add(id);
  try {
    const { doc, saved } = open;
    const { revision } = await call('item.save', { id, doc, revision: saved.revision });
    settle(id, doc, revision);
    return 'saved';
  } catch (error) {
    if (!(error instanceof EngineError) || error.code !== 'conflict') throw error;
    return (await joinDoc(id)) ? await saveDoc(id) : 'conflict';
  } finally {
    saving.delete(id);
  }
}

/** Người dùng có thể đã gõ tiếp trong lúc đang lưu, nên chỉ đổi mốc so sánh. */
function settle(id: string, doc: Doc, revision: string): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, saved: { doc, revision }, dirty: !equal(now.doc, doc), outside: null });
  keep(id);
}

/**
 * Ghép bản mới trong file vào chữ đang sửa. `false` khi hai bên cùng sửa một chỗ, và người dùng phải
 * chọn.
 */
async function joinDoc(id: string): Promise<boolean> {
  for (;;) {
    const open = docOf(id);
    if (!open?.saved) return true;
    const params = { id, base: open.saved.doc, mine: open.doc };
    const { doc, conflicts, theirs, revision } = await call('item.reconcile', params);
    const now = docOf(id);
    // Vừa gõ thêm, hoặc vừa lưu xong, thì ghép lại từ bản mới nhất.
    if (now && (now.doc !== open.doc || now.saved !== open.saved)) continue;
    if (!now) return true;
    if (conflicts.length) {
      put({ ...now, outside: 'changed' });
      return false;
    }
    if (!equal(doc, theirs) && !equal(doc, now.doc)) {
      toast(t('Đã ghép bản mới trong file vào “{name}”', { name: doc.name }), {
        description: t('File vừa bị sửa ở ngoài app, nhưng ở chỗ khác với chỗ bạn đang sửa.'),
      });
    }
    settleDoc(id, doc, { doc: theirs, revision });
    return true;
  }
}

/** Đặt bản đang sửa và bản trong file, sau khi đã biết giữ gì của bên nào. */
export function settleDoc(id: string, doc: Doc, saved: { doc: Doc; revision: string }): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, doc, saved, dirty: !equal(doc, saved.doc), outside: null });
  keep(id);
}

/** Request chưa lưu vừa có chỗ trong cây; tab của nó đổi sang ID mới. */
export async function placeDoc(id: string, parent: string, name: string): Promise<string> {
  const open = docOf(id);
  if (!open) throw new Error(t('Request này không còn mở'));
  const doc = { ...open.doc, name } as Doc;
  const created = await call('item.create', { doc, place: { parent } });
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
    const named = (doc: Doc) => ({ ...doc, name }) as Doc;
    put({ ...open, doc: named(open.doc), saved: { doc: named(open.saved.doc), revision } });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/** So những phần tử đang mở với file của chúng. */
async function follow(ids: string[]): Promise<void> {
  for (const id of ids) {
    const failed = Boolean(useDocs.getState().problems[id]);
    if (failed && !docOf(id)) await readDoc(id);
    if (!docOf(id)?.saved || saving.has(id)) continue;
    try {
      await meet(id, await call('item.read', { id }));
    } catch (error) {
      if (!(error instanceof EngineError)) continue;
      if (error.code === 'notFound') lose(id);
      // Không có gì chưa lưu thì cho thấy ngay file đang hỏng chỗ nào.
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
  // File vừa được sửa cho hết hỏng thì lời báo lỗi phải mất đi.
  else if (useDocs.getState().problems[id]) put(now);
}

function lose(id: string): void {
  const open = docOf(id);
  if (open?.dirty) put({ ...open, outside: 'removed' });
  else if (open) forgetDoc(id);
}

onEngine('itemsChanged', ({ changed, removed }) => {
  removed.forEach(lose);
  void follow(changed);
});
/** File có thể đã đổi trong lúc app tắt, hoặc trong lúc mất liên lạc với phần ruột. */
export const checkDrafts = (): Promise<void> => follow(Object.keys(useDocs.getState().docs));
onEngine('resync', () => void checkDrafts());

/** File đã mất nhưng người dùng muốn giữ chữ đang sửa: tab thành request chưa lưu. */
export function detachDoc(id: string): void {
  const open = docOf(id);
  if (!open) return;
  const parent = nodeOf(open.parent) ? open.parent : null;
  put({ ...open, saved: null, parent, dirty: true, outside: null });
  keep(id);
}

export function useDoc<K extends Kind>(id: string): DocOf<K> | undefined {
  return useDocs((state) => state.docs[id]?.doc as DocOf<K> | undefined);
}
