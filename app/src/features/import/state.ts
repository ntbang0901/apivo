import { create } from 'zustand';
import type {
  FormatInfo,
  ImportDone,
  ImportError,
  ImportFile,
  ImportPlan,
  ImportSource,
  JsonValue,
} from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { nodeOf, reloadTree } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { type Choice, choiceAfter, choiceFor, describeDone, toApply } from './choices';
import { foldersOf, isAddress, sourcesFrom } from './sources';

export type Page = 'input' | 'migrate' | 'preview' | 'done';

export interface RepoPick {
  branch?: string;
  folder?: string;
}

export interface Finished {
  id: string;
  done: ImportDone;
}

interface ImportState {
  /** Lần nhập đang mở. `null` là hộp thoại đang đóng. */
  id: string | null;
  page: Page;
  formats: FormatInfo[];
  /** Mọi thứ đã đưa vào từ lúc mở hộp, vì thả thêm file là thêm vào chứ không phải làm lại. */
  sources: ImportSource[];
  /** Nguồn của lần đọc đang chạy, để thả thêm lúc này không làm mất chúng. */
  pending: ImportSource[] | null;
  text: string;
  /** Nhánh và thư mục người dùng tự chọn cho địa chỉ repo đang gõ. */
  picked: RepoPick;
  /** An address that does not read as a repository, although git says it is one. */
  probed: string | null;
  reading: boolean;
  /** File đang được đọc lại theo cách khác. */
  rereading: string | null;
  applying: boolean;
  problem: ImportError | null;
  plan: ImportPlan | null;
  choices: Record<string, Choice>;
  current: string | null;
  /** Collection hay folder mà người dùng bấm "Nhập vào đây". */
  place: string | null;
  finished: Finished | null;
}

const CLOSED: Omit<ImportState, 'formats' | 'finished'> = {
  id: null,
  page: 'input',
  sources: [],
  pending: null,
  text: '',
  picked: {},
  probed: null,
  reading: false,
  rereading: null,
  applying: false,
  problem: null,
  plan: null,
  choices: {},
  current: null,
  place: null,
};

export const useImport = create<ImportState>(() => ({ ...CLOSED, formats: [], finished: null }));

const set = useImport.setState;
const get = useImport.getState;

/** Lần đọc mới nhất. Kết quả của lần cũ về sau thì bỏ. */
let latest = 0;

/** Bộ đếm số lần thôi đọc, để file còn đang mở dở thì không vào lần nhập sau. */
let stops = 0;

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id !== before.workspace?.id) set({ finished: null });
});

export function begin(options: { place?: string; page?: Page } = {}): void {
  set({
    ...CLOSED,
    id: crypto.randomUUID(),
    page: options.page ?? 'input',
    place: options.place ?? null,
  });
  if (!get().formats.length) {
    void attempt(t('Could not load the list of formats'), async () =>
      set({ formats: await call('import.formats') }),
    );
  }
}

export function end(): void {
  const { id } = get();
  forget();
  set(CLOSED);
  discard(id);
}

function forget(): void {
  latest += 1;
  stops += 1;
  asking = null;
}

/** Phần ruột không trả lời thì nó cũng không còn giữ bản kế hoạch nào. */
function discard(id: string | null): void {
  if (id) call('import.close', { id }).catch(() => {});
}

/** Thôi đọc. Đang xem trước thì những gì đã đọc vẫn còn. */
export function stopReading(): void {
  const { id, plan } = get();
  forget();
  set({ reading: false, pending: null });
  // Đóng là bỏ luôn bản kế hoạch, nên chỉ đóng khi chưa có bản nào.
  if (!plan) discard(id);
}

/** Bỏ những gì đã đưa vào và quay lại bước đầu, giữ chữ đã gõ. */
export function startOver(): void {
  const { id, text, picked, place } = get();
  forget();
  set({ ...CLOSED, id, text, picked, place });
  discard(id);
}

/** The question to git whose answer is still wanted. Anything the user does next replaces it. */
let asking: symbol | null = null;

/** Takes what the user is typing. */
export function changeText(text: string): void {
  // The answer about the old address no longer matters, and nothing else would end the waiting line.
  if (asking) set({ reading: false });
  asking = null;
  set({ text, picked: {}, probed: null, problem: null });
}

/** Reads pasted or submitted text. A repository address stops first, to choose a branch and folder. */
export async function takeText(text: string): Promise<void> {
  const { id, page } = get();
  if (page !== 'preview') set({ text, picked: {}, probed: null, page: 'input', problem: null });
  if (page !== 'preview' && isAddress(text)) {
    const address = text.trim();
    const repo = await call('import.address', { text: address }).catch(() => null);
    if (repo || get().id !== id || get().text !== text) return;
    // A self-hosted Git server does not show in its address, so git has to be asked.
    const mine = Symbol();
    asking = mine;
    set({ reading: true });
    const found = await call('import.probe', { text: address }).catch(() => null);
    if (asking !== mine) return;
    asking = null;
    set({ reading: false, probed: found ? address : null });
    if (found) return;
  }
  await addSources([{ type: 'text', text }]);
}

/** Đọc địa chỉ repo với nhánh và thư mục đã chọn. */
export function readRepo(): Promise<void> {
  const { text, picked, probed } = get();
  // Send the empty branch too: that tells the engine this address is a repository and not a file.
  const chosen = probed === text.trim() ? { branch: '', folder: '', ...picked } : picked;
  return addSources([{ type: 'text', text, ...chosen }]);
}

export async function addSources(added: ImportSource[]): Promise<void> {
  const { id, applying } = get();
  if (!id || !added.length || applying) return;
  asking = null;
  const sources = [...before(added), ...added];
  const turn = ++latest;
  set({ reading: true, pending: sources, problem: null });
  try {
    const next = await call('import.read', { id, sources });
    if (turn === latest) show(next, sources);
  } catch (error) {
    if (turn !== latest) return;
    set({ reading: false, pending: null });
    // Đang xem trước thì những gì đã đọc vẫn còn đó, chỉ phần vừa thêm là hỏng.
    if (get().page === 'preview') toastError(t('Could not read it'), error);
    else set({ problem: { message: errorMessage(error), line: null, column: null } });
  }
}

/** Những gì đã đưa vào mà phần mới sẽ đứng cạnh. */
function before(added: ImportSource[]): ImportSource[] {
  const { page, sources, pending } = get();
  if (page === 'preview') return pending ?? sources;
  // Chữ trong ô nhập thay cho chữ cũ, còn file thì cộng thêm.
  const isText = [...(pending ?? []), ...added].some(({ type }) => type === 'text');
  return isText ? [] : (pending ?? []);
}

export async function addFiles(data: DataTransfer): Promise<void> {
  const { pending, sources, page, applying } = get();
  if (applying) return;
  const known = pending ?? (page === 'preview' ? sources : []);
  const opening = sourcesFrom(data, foldersOf(known));
  const since = stops;
  asking = null;
  // Mở vài nghìn file mất vài giây, không báo gì thì tưởng là thả trượt.
  set({ reading: true, problem: null });
  const added = await attempt(t('Could not read it'), () => opening);
  if (since !== stops) return;
  if (added?.length) await addSources(added);
  else set({ reading: get().pending !== null });
}

function show(plan: ImportPlan, sources: ImportSource[]): void {
  const { choices, place, plan: old, current } = get();
  const { files, ignoredCount } = plan;
  const [first] = files;
  const isText = sources.length === 1 && sources[0]?.type === 'text';
  if (!first) {
    const message = ignoredCount
      ? t('None of the {count} {count:file|files} here can be imported', { count: ignoredCount })
      : t('There are no files here');
    set({ reading: false, pending: null, problem: { message, line: null, column: null } });
    return;
  }
  if (isText && files.length === 1 && first.error) {
    set({ reading: false, pending: null, problem: first.error });
    return;
  }
  // File trên đĩa có thể vừa đổi, lúc đó lựa chọn cũ không còn khớp với những gì bên trong.
  const seen = new Map(old?.files.map((file) => [file.id, JSON.stringify(file)]));
  const kept = (file: ImportFile) =>
    seen.get(file.id) === JSON.stringify(file) ? choices[file.id] : undefined;
  // Vừa thêm file thì người dùng muốn thấy chính nó. File .env đi kèm chỉ là phần phụ của collection.
  const added = files.filter(({ id, error }) => !seen.has(id) && !error);
  const main = added.find(({ collections, requests }) => collections.length || requests.length);
  set({
    reading: false,
    pending: null,
    page: 'preview',
    plan,
    sources,
    choices: Object.fromEntries(
      files.map((file) => [file.id, kept(file) ?? choiceFor(file, place)]),
    ),
    current: (main ?? added[0] ?? files.find(({ id }) => id === current) ?? first).id,
  });
}

export function choose(file: string, change: Partial<Choice>): void {
  set(({ choices }) => {
    const old = choices[file];
    return old ? { choices: { ...choices, [file]: { ...old, ...change } } } : {};
  });
}

export function chooseAll(change: (file: ImportFile, choice: Choice) => Choice): void {
  set(({ choices, plan }) => ({
    choices: Object.fromEntries(
      (plan?.files ?? []).flatMap((file) => {
        const choice = choices[file.id];
        return choice ? [[file.id, change(file, choice)]] : [];
      }),
    ),
  }));
}

/** Các lần đọc lại chạy lần lượt, để phần ruột giữ đúng lựa chọn cuối cùng. */
let queue: Promise<unknown> = Promise.resolve();

/** Đọc lại một file theo cách khác, ví dụ cách gom request thành folder. */
export async function setOption(file: ImportFile, option: string, value: JsonValue): Promise<void> {
  const { id } = get();
  if (!id) return;
  const options = { ...file.chosen, [option]: value };
  // Hiện ngay, để bật hai lựa chọn liền nhau thì cái sau không bỏ mất cái trước.
  replaceFile({ ...file, chosen: options });
  const isLatest = () => fileOf(file.id)?.chosen === options;
  set({ rereading: file.id });
  const turn = queue.then(async () => {
    if (!isLatest()) return null;
    return attempt(t('Could not read the file again'), () =>
      call('import.options', { id, file: file.id, options }),
    );
  });
  queue = turn;
  const next = await turn;
  if (!isLatest()) return;
  if (get().rereading === file.id) set({ rereading: null });
  if (!next) return replaceFile(file);
  replaceFile(next);
  const old = get().choices[next.id];
  const choice = old ? choiceAfter(file, next, old) : choiceFor(next, get().place);
  set(({ choices }) => ({ choices: { ...choices, [next.id]: choice } }));
}

const fileOf = (id: string) => get().plan?.files.find((file) => file.id === id);

function replaceFile(file: ImportFile): void {
  set(({ plan }) => ({
    plan: plan && { ...plan, files: plan.files.map((one) => (one.id === file.id ? file : one)) },
  }));
}

/** Ghi vào workspace. Trả về `true` khi xong mà không có gì phải xem lại. */
export async function applyImport(): Promise<boolean> {
  const { id, applying } = get();
  if (!id || applying) return false;
  set({ applying: true });
  await queue;
  const { plan, choices } = get();
  const done = await attempt(t('Could not import. The workspace is unchanged.'), () =>
    call('import.apply', { id, choices: toApply(plan?.files ?? [], choices) }),
  );
  if (!done) {
    set({ applying: false });
    return false;
  }
  const finished = { id, done };
  const isClean = done.notes.length === 0;
  await attempt(t('Imported, but the tree could not be reloaded'), reloadTree);
  set({ applying: false, finished, ...(isClean ? {} : { page: 'done' }) });
  if (isClean) {
    toast(t('Imported {what}', { what: describeDone(done) }), {
      kind: 'ok',
      action: { label: t('Undo'), run: () => void undoImport(finished) },
    });
  }
  const [first] = [...done.items].sort((a, b) => rank(a.kind) - rank(b.kind));
  if (first) reveal(first.id);
  return isClean;
}

/** Người vừa nhập muốn thấy collection trước, rồi mới tới môi trường. */
const rank = (kind: string) => (kind === 'environment' ? 1 : 0);

export function reveal(id: string): void {
  openItem(id);
  // Môi trường không nằm trong cây.
  if (nodeOf(id)?.kind !== 'environment') runCommand('view.revealInTree');
}

export async function undoImport({ id }: { id: string }): Promise<void> {
  await attempt(t("Couldn't undo"), async () => {
    await call('import.undo', { id });
    if (get().finished?.id === id) set({ finished: null });
    toast(t('Undone. Everything is as it was before the import.'), { kind: 'ok' });
  });
}
