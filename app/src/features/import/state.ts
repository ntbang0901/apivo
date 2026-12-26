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
import { openItem } from '@/state/tabs';
import { nodeOf, reloadTree } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { type Choice, choiceFor, describeDone, toApply } from './choices';
import { sourcesFrom } from './sources';

export type Page = 'input' | 'migrate' | 'preview' | 'done';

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
  text: string;
  reading: boolean;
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
  text: '',
  reading: false,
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

export function begin(options: { place?: string; page?: Page } = {}): void {
  set({
    ...CLOSED,
    id: crypto.randomUUID(),
    page: options.page ?? 'input',
    place: options.place ?? null,
  });
  if (!get().formats.length) {
    void attempt(t('Chưa tải được danh sách định dạng'), async () =>
      set({ formats: await call('import.formats') }),
    );
  }
}

export function end(): void {
  const { id } = get();
  latest += 1;
  set(CLOSED);
  if (id) void call('import.close', { id });
}

/** Thôi đọc. Đang xem trước thì những gì đã đọc vẫn còn. */
export function stopReading(): void {
  const { id, plan } = get();
  latest += 1;
  set({ reading: false });
  // Đóng là bỏ luôn bản kế hoạch, nên chỉ đóng khi chưa có bản nào.
  if (id && !plan) void call('import.close', { id });
}

/** Bỏ những gì đã đưa vào và quay lại bước đầu, giữ chữ đã gõ. */
export function startOver(): void {
  const { id, text, place, formats, finished } = get();
  latest += 1;
  set({ ...CLOSED, id, text, place, formats, finished });
  if (id) void call('import.close', { id });
}

export async function addSources(added: ImportSource[]): Promise<void> {
  const { id, page, sources: known, plan } = get();
  if (!id || !added.length) return;
  const sources = page === 'preview' && plan ? [...known, ...added] : added;
  const turn = ++latest;
  set({ reading: true, problem: null });
  try {
    const next = await call('import.read', { id, sources });
    if (turn === latest) show(next, sources);
  } catch (error) {
    if (turn !== latest) return;
    set({ reading: false });
    // Đang xem trước thì những gì đã đọc vẫn còn đó, chỉ phần vừa thêm là hỏng.
    if (get().page === 'preview') toastError(t('Chưa đọc được'), error);
    else set({ problem: { message: errorMessage(error), line: null, column: null } });
  }
}

export async function addFiles(data: DataTransfer): Promise<void> {
  const reading = sourcesFrom(data);
  await attempt(t('Chưa đọc được'), async () => addSources(await reading));
}

function show(plan: ImportPlan, sources: ImportSource[]): void {
  const { choices, place, plan: old } = get();
  const { files, ignoredCount } = plan;
  const [first] = files;
  const isText = sources.length === 1 && sources[0]?.type === 'text';
  if (!first) {
    const message = ignoredCount
      ? t('Trong {count} file ở đây không có file nào nhập được', { count: ignoredCount })
      : t('Ở đây không có file nào');
    set({ reading: false, problem: { message, line: null, column: null } });
    return;
  }
  if (isText && files.length === 1 && first.error) {
    set({ reading: false, problem: first.error });
    return;
  }
  const before = new Map(old?.files.map((file) => [file.id, file.name]));
  const kept = (file: ImportFile) =>
    before.get(file.id) === file.name ? choices[file.id] : undefined;
  set({
    reading: false,
    page: 'preview',
    plan,
    sources,
    choices: Object.fromEntries(
      files.map((file) => [file.id, kept(file) ?? choiceFor(file, place)]),
    ),
    current: (files.find((file) => !file.error) ?? first).id,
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

/** Đọc lại một file theo cách khác, ví dụ cách gom request thành folder. */
export async function setOption(file: ImportFile, option: string, value: JsonValue): Promise<void> {
  const { id, place } = get();
  if (!id) return;
  const options = { ...file.chosen, [option]: value };
  await attempt(t('Chưa đọc lại được file'), async () => {
    const next = await call('import.options', { id, file: file.id, options });
    set(({ plan, choices }) => ({
      plan: plan && { ...plan, files: plan.files.map((one) => (one.id === next.id ? next : one)) },
      choices: {
        ...choices,
        [next.id]: { ...choiceFor(next, place), on: choices[next.id]?.on ?? !next.error },
      },
    }));
  });
}

/** Ghi vào workspace. Trả về `true` khi xong mà không có gì phải xem lại. */
export async function applyImport(): Promise<boolean> {
  const { id, plan, choices } = get();
  if (!id || !plan) return false;
  set({ applying: true });
  const done = await attempt(t('Chưa nhập được, workspace vẫn như cũ'), () =>
    call('import.apply', { id, choices: toApply(plan.files, choices) }),
  );
  set({ applying: false });
  if (!done) return false;
  const finished = { id, done };
  const isClean = done.notes.length === 0;
  set(isClean ? { finished } : { finished, page: 'done' });
  await reloadTree();
  if (isClean) {
    toast(t('Đã nhập {what}', { what: describeDone(done) }), {
      kind: 'ok',
      action: { label: t('Hoàn tác'), run: () => void undoImport(finished) },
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
  await attempt(t('Chưa hoàn tác được'), async () => {
    await call('import.undo', { id });
    if (get().finished?.id === id) set({ finished: null });
    toast(t('Đã hoàn tác, mọi thứ về như trước khi nhập'), { kind: 'ok' });
  });
}
