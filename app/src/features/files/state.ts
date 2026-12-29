import { create } from 'zustand';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { fileWritten } from '@/features/parts/fileStamp';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { toast } from '@/ui/toast';

export interface OpenFile {
  /** The text in the editor. */
  text: string;
  /** The text on disk at the last read or save. */
  saved: string;
  revision: string;
  /** Why it could not be read or saved. */
  problem: string | null;
  /** The file on disk changed while it was being edited. */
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

/** Unsaved text is remembered so reloading or closing the app does not lose it. */
interface Draft {
  text: string;
  revision: string;
}

/** Longer than this, recording after every pause slows the app. */
const LONGEST = 200_000;
const draftKey = (path: string) => `file ${path}`;

/**
 * Remembers half-edited text. Only pass text already checked to hold no secret variable values, `null` when
 * it does: those must not stay on the machine as plain text.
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

/**
 * Reads from disk. If the file changed while editing, keep the edited text and report it, unless `discard`.
 */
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

/** `over` overwrites the version someone else just changed. */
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
    toast(t('File saved'), { kind: 'ok' });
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
