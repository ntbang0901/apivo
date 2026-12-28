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
  /** Mở ra từ lịch sử mà chưa ai sửa gì, nên bỏ đi cũng không mất gì. */
  copied?: boolean;
  /** Bản trống lúc mới tạo. Request thì so với request trống, không cần giữ. */
  blank?: Doc;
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
/** Số việc đang đổi nhiều file một lúc, và những phần tử nằm chờ chúng xong. */
let together = 0;
const waiting = new Set<string>();
/** Những phần tử mà chữ đang hiện là do gõ ở chính cửa sổ này. */
const typedHere = new Set<string>();

export const docOf = (id: string): OpenDoc | undefined => useDocs.getState().docs[id];

function put(doc: OpenDoc): void {
  useDocs.setState(({ docs, problems: { [doc.id]: _, ...problems } }) => ({
    docs: { ...docs, [doc.id]: doc },
    problems,
  }));
}

const draftKey = (id: string) => `draft ${id}`;

/** Bản nháp được giữ qua những lần tắt app, kể cả khi máy tắt đột ngột. */
function keep(id: string): void {
  writeLater(draftKey(id), SAVE_DELAY, () => {
    const open = docOf(id);
    return open && (open.dirty || !open.saved)
      ? call('draft.save', { id, draft: open as unknown as JsonValue, window: WINDOW })
      : call('draft.remove', { id, window: WINDOW });
  });
}

/** Chữ này được gõ ở cửa sổ khác, nên việc tự lưu cũng là của cửa sổ đó. */
export const isTypedElsewhere = (id: string): boolean => !typedHere.has(id);

/**
 * Cửa sổ khác vừa ghi hoặc bỏ nháp. Trả về `gone` khi request chưa lưu đã bị bỏ ở đó, để nơi gọi đóng
 * tab của nó.
 */
export async function followDraft(id: string): Promise<'gone' | undefined> {
  if (isWaiting(draftKey(id))) return;
  const isHere = whileHere();
  const draft = (await call('draft.read', { id })) as unknown as OpenDoc | null;
  // Người dùng có thể vừa gõ tiếp ở đây, hoặc sang workspace khác, trong lúc đợi.
  if (isWaiting(draftKey(id)) || !isHere()) return;
  if (draft) {
    typedHere.delete(id);
    put(draft);
    return;
  }
  const mine = docOf(id);
  if (!mine || (mine.saved && !mine.dirty)) return;
  // Chữ gõ ở đây thì cửa sổ khác không bỏ thay được.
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

/** Đọc phần tử nếu chưa mở. Gọi nhiều lần cũng chỉ đọc một lần. */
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

/** Chỉ bản đã nằm trong cây mới theo được một bản gốc. */
function unlinked<D extends Partial<RequestDoc>>({ link: _, ...doc }: D): Omit<D, 'link'> {
  return doc;
}

export interface DraftOptions {
  /** Xem `OpenDoc.copied`. */
  copied?: boolean;
  /** `doc` còn trống, nên chưa gõ gì thêm thì đóng tab là bỏ. */
  blank?: boolean;
}

/** Một mục chưa có chỗ trong cây, nằm trong Nháp cho tới khi người dùng lưu. */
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

/** Thay cả bản đang sửa bằng bản mà người dùng vừa chọn ở cửa sổ này. */
export function rewrite({ copied: _, ...open }: OpenDoc): void {
  typedHere.add(open.id);
  put({ ...open, dirty: !equal(open.doc, open.saved?.doc) });
  keep(open.id);
}

/** Đổi nơi một request chưa lưu lấy biến và xác thực. Request đã lưu thì chỗ của nó là trong cây. */
export function moveDraft(id: string, parent: string | null): void {
  const open = docOf(id);
  if (open && !open.saved && open.parent !== parent) rewrite({ ...open, parent });
}

/**
 * `unplaced` là request chưa có chỗ trong cây, nơi gọi phải hỏi người dùng lưu vào đâu. `left` là
 * người dùng đã sang workspace khác khi chưa lưu xong, chữ của họ vẫn còn trong nháp ở workspace cũ.
 * `blocked` là bản đang sửa chưa được phép ghi vào file, chữ vẫn còn trong nháp.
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

/** Người dùng có thể đã gõ tiếp trong lúc đang lưu, nên chỉ đổi mốc so sánh. */
function settle(id: string, doc: Doc, revision: string): void {
  const now = docOf(id);
  if (!now) return;
  put({ ...now, saved: { doc, revision }, dirty: !equal(now.doc, doc), outside: null, kept: [] });
  keep(id);
}

/**
 * Ghép bản mới trong file vào chữ đang sửa. `false` khi hai bên cùng sửa một chỗ, và người dùng phải
 * chọn.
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
    // Vừa gõ thêm, hoặc vừa lưu xong, thì ghép lại từ bản mới nhất.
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

/** Đặt bản đang sửa và bản trong file, sau khi đã biết giữ gì của bên nào. */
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

/** Mục chưa lưu vừa có chỗ trong cây; tab của nó đổi sang ID mới. */
export async function placeDoc(id: string, place: Spot, name: string): Promise<string> {
  const open = docOf(id);
  if (!open || !isItem(open.doc.kind)) throw new Error(t('This item is no longer open'));
  // Bản đã lưu thì vẫn còn đó, đây là thêm một bản nữa.
  const own = open.saved && open.doc.kind === 'request' ? renewExamples(open.doc) : open.doc;
  const doc: Doc = own.kind === 'request' ? { ...unlinked(own), name } : { ...own, name };
  if (!(await mayWrite(id, doc))) throw new Error(blockedSave());
  const created = await call('item.create', { doc, place });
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
 * Lưu một giá trị để dùng được ngay bằng `{{tên}}`. Biến bí mật phải có tên trong file, nên nơi chứa
 * nó mà đang được sửa dở thì dòng đó cũng vào bản đang sửa, không thành xung đột.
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
 * Sửa một phần tử ngay trong file mà không cần mở nó, ví dụ xếp lại các ví dụ của request từ trong cây. Nếu nó
 * đang mở thì tab đổi theo, còn chữ chưa lưu ở phần khác vẫn chưa lưu.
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
    // File đã khác với lúc mở tab: để yên cho lần so với file báo người dùng.
    if (!isHere() || open?.saved?.revision !== old.revision) return;
    const now = amend(open.doc);
    put({ ...open, doc: now, saved: { doc, revision }, dirty: !equal(now, doc) });
    keep(id);
  } finally {
    saving.delete(id);
  }
}

/** Mọi bản đang sửa khác với file, để phần ruột làm trên đúng thứ người dùng đang thấy. */
export function editedDocs(): EditedDoc[] {
  return Object.values(useDocs.getState().docs)
    .filter(({ dirty, saved }) => dirty || !saved)
    .map(({ id, doc, parent }) => ({ id, doc, ...(parent ? { parent } : {}) }));
}

/** Một phần tử mà phần ruột vừa đổi, ở trong file hoặc trong bản đang sửa. */
export interface Changed {
  id: string;
  draft: Doc | null;
  saved: { doc: Doc; revision: string } | null;
}

/**
 * Để phần ruột đổi nhiều phần tử trong một việc, kể cả những bản chưa lưu, rồi đưa kết quả vào các
 * tab đang mở. Ai gõ tiếp trong lúc đó thì chữ của họ được ghép với bản mới như khi file đổi ở ngoài.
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

/** So những phần tử đang mở với file của chúng. */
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
  // File từng hỏng hoặc mất rồi về đúng bản cũ, ví dụ sau khi hoàn tác việc xóa.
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
/** So lại một phần tử với file của nó, khi bản đang sửa vừa được đặt lại từ trí nhớ. */
export const followFile = (id: string): Promise<void> => follow([id]);

/** File có thể đã đổi trong lúc app tắt, hoặc trong lúc mất liên lạc với phần ruột. */
export const checkDrafts = (): Promise<void> => follow(Object.keys(useDocs.getState().docs));
onEngine('resync', () => void checkDrafts());

/** File đã mất nhưng người dùng muốn giữ chữ đang sửa: tab thành mục chưa lưu. */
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
