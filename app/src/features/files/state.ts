import { create } from 'zustand';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { fileWritten } from '@/features/parts/fileStamp';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { toast } from '@/ui/toast';

export interface OpenFile {
  /** Chữ trong khung soạn. */
  text: string;
  /** Chữ trên đĩa lúc đọc hay lưu gần nhất. */
  saved: string;
  revision: string;
  /** Vì sao chưa đọc hay chưa lưu được. */
  problem: string | null;
  /** File trên đĩa đã đổi trong lúc đang sửa dở. */
  outside: boolean;
  saving: boolean;
}

export const useFiles = create<{ open: Record<string, OpenFile> }>(() => ({ open: {} }));

const EMPTY: OpenFile = {
  text: '',
  saved: '',
  revision: '',
  problem: null,
  outside: false,
  saving: false,
};

export const isDirty = (file: OpenFile | undefined): boolean =>
  file !== undefined && file.text !== file.saved;

/** Chữ chưa lưu được nhớ lại để tải lại trang hay tắt app không làm mất nó. */
interface Draft {
  text: string;
  revision: string;
}

/** Dài hơn thế này mà ghi lại sau mỗi lần ngừng gõ thì app chậm đi. */
const LONGEST = 200_000;
const draftKey = (path: string) => `file ${path}`;

/**
 * Nhớ chữ đang sửa dở. Chỉ đưa vào đây chữ đã soát và không có giá trị của biến bí mật, `null` khi có:
 * thứ đó không được nằm lại trên máy dưới dạng chữ thường.
 */
export function keep(path: string, text: string | null): void {
  const file = useFiles.getState().open[path];
  if (!file) return;
  const isKept = text !== null && text !== file.saved && text.length <= LONGEST;
  const draft: Draft | null = isKept ? { text, revision: file.revision } : null;
  if (draft || recall<Draft | null>(draftKey(path), null)) remember(draftKey(path), draft);
}

const put = (path: string, change: Partial<OpenFile>) =>
  useFiles.setState(({ open }) => ({
    open: { ...open, [path]: { ...(open[path] ?? EMPTY), ...change } },
  }));

export const type = (path: string, text: string): void => put(path, { text });

export function forget(path: string): void {
  if (recall<Draft | null>(draftKey(path), null)) remember(draftKey(path), null);
  useFiles.setState(({ open: { [path]: _, ...open } }) => ({ open }));
}

/** Đọc từ đĩa. Đang sửa dở mà file đổi thì giữ chữ đang sửa và báo, trừ khi `discard`. */
export async function load(path: string, discard = false): Promise<void> {
  const here = whileHere();
  try {
    const read = await call('file.read', { path });
    if (!here()) return;
    const known = useFiles.getState().open[path];
    if (!discard && isDirty(known)) {
      if (known && known.revision !== read.revision) put(path, { outside: true });
      return;
    }
    const draft = known || discard ? null : recall<Draft | null>(draftKey(path), null);
    put(path, {
      text: draft?.text ?? read.text,
      saved: read.text,
      revision: draft?.revision ?? read.revision,
      problem: null,
      outside: draft !== null && draft.revision !== read.revision,
    });
    if (discard) keep(path, null);
  } catch (error) {
    if (here()) put(path, { problem: errorMessage(error) });
  }
}

/** `over` là ghi đè lên bản mà chỗ khác vừa sửa. */
export async function save(path: string, over = false): Promise<void> {
  const file = useFiles.getState().open[path];
  if (!file || file.saving || !(over || isDirty(file))) return;
  const here = whileHere();
  put(path, { saving: true, problem: null });
  try {
    const revision = over ? (await call('file.read', { path })).revision : file.revision;
    const { text } = file;
    const saved = await call('file.save', { path, text, revision });
    if (!here()) return;
    put(path, { saved: text, revision: saved.revision, outside: false, saving: false });
    keep(path, null);
    fileWritten();
    toast(t('Đã lưu file'), { kind: 'ok' });
  } catch (error) {
    if (!here()) return;
    const moved = error instanceof EngineError && error.code === 'conflict';
    put(path, { saving: false, outside: moved, problem: moved ? null : errorMessage(error) });
  }
}

let watching = false;

export function watchFiles(): void {
  if (watching) return;
  watching = true;
  const reread = () => Object.keys(useFiles.getState().open).forEach((path) => void load(path));
  onEngine('itemsChanged', reread);
  window.addEventListener('focus', reread);
  useSession.subscribe(({ workspace }, before) => {
    if (workspace?.id !== before.workspace?.id) useFiles.setState({ open: {} });
  });
}
