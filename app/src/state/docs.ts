import { create } from 'zustand';
import type { Doc, JsonValue, Kind, RequestDoc, SetValue } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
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

/** Đổi nơi một request chưa lưu lấy biến và xác thực. Request đã lưu thì chỗ của nó là trong cây. */
export function moveDraft(id: string, parent: string | null): void {
  const open = docOf(id);
  if (!open || open.saved || open.parent === parent) return;
  put({ ...open, parent });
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
  put({ ...now, saved: { doc, revision }, dirty: !equal(now.doc, doc), outside: null });
  keep(id);
}

/** Request chưa lưu vừa có chỗ trong cây; tab của nó đổi sang ID mới. */
export async function placeDoc(id: string, parent: string, name: string): Promise<string> {
  const open = docOf(id);
  if (!open) throw new Error(t('Request này không còn mở'));
  const doc = { ...open.doc, name } as Doc;
  const created = await call('item.create', { doc, place: { parent } });
  // Các lần gửi trước lúc lưu vẫn là của request này. Hỏng thì chỉ mất đường tìm lại từ request,
  // còn trong lịch sử chung thì vẫn đủ.
  if (!open.saved) await call('history.adopt', { from: id, to: created.id }).catch(() => {});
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

/**
 * Lưu một giá trị để dùng được ngay bằng `{{tên}}`. Biến bí mật phải có tên trong file, nên nơi chứa
 * nó mà đang được sửa dở thì dòng đó cũng vào bản đang sửa, không thành xung đột.
 */
export async function keepValue(value: SetValue): Promise<void> {
  const { scope, name } = value;
  saving.add(scope);
  try {
    await call('variables.keep', value);
    const open = docOf(scope);
    if (!open?.saved || open.outside) return;
    const fresh = await call('item.read', { id: scope });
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
  if (!now?.saved || now.saved.revision === fresh.revision) return;
  if (now.dirty && !equal(now.doc, fresh.doc)) {
    put({ ...now, outside: 'changed' });
    return;
  }
  put({ ...now, doc: fresh.doc, saved: fresh, dirty: false, outside: null });
  keep(id);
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
