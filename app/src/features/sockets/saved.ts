import { create } from 'zustand';
import type { SavedMessage, SocketMessage } from '@/engine/api';
import { undoable } from '@/features/parts/undo';
import { formatNumber, t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { namedOr } from '@/ui/ItemName';

/** Which saved message is in each tab's editor. */
export const useLoadedMessage = create<Record<string, string>>(() => ({}));

const markLoaded = (id: string, message: string): void =>
  useLoadedMessage.setState({ [id]: message });

/** The saved message being renamed. */
export const useRenaming = create<{ message: string | null }>(() => ({ message: null }));

export const rename = (message: string | null): void => useRenaming.setState({ message });

const messagesOf = (id: string): SavedMessage[] => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'websocket' ? doc.messages : [];
};

const change = (id: string, next: (messages: SavedMessage[]) => SavedMessage[]) =>
  editDoc<'websocket'>(id, ({ messages }) => ({ messages: next(messages) }));

/** The suggested name: the first line of the content. */
function nameOf({ text }: SocketMessage, count: number): string {
  const line = text
    .split('\n')
    .map((line) => line.trim())
    .find(Boolean);
  if (!line) return t('Message {number}', { number: formatNumber(count + 1) });
  // Cutting in the middle of an emoji leaves half a character, and the file cannot be written.
  const letters = [...line];
  return letters.length > 40 ? `${letters.slice(0, 40).join('')}…` : line;
}

/** Saves the message being written as a new one, then opens its naming field. */
export function saveComposed(id: string): void {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'websocket') return;
  const saved = {
    ...doc.message,
    id: crypto.randomUUID(),
    name: nameOf(doc.message, doc.messages.length),
  };
  change(id, (messages) => [...messages, saved]);
  markLoaded(id, saved.id);
  rename(saved.id);
}

export function updateSaved(id: string, message: string): void {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'websocket') return;
  change(id, (all) => all.map((one) => (one.id === message ? { ...one, ...doc.message } : one)));
}

/** Puts a saved message into the editor. Unsaved text there can be brought back. */
export function loadSaved(id: string, saved: SavedMessage): void {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'websocket') return;
  const before = doc.message;
  const isKept =
    !before.text.trim() ||
    doc.messages.some((one) => one.type === before.type && one.text === before.text);
  editDoc<'websocket'>(id, { message: { type: saved.type, text: saved.text } });
  markLoaded(id, saved.id);
  if (isKept) return;
  undoable(t('Replaced the message being written'), () =>
    editDoc<'websocket'>(id, { message: before }),
  );
}

export const renameSaved = (id: string, message: string, name: string): void =>
  change(id, (all) => all.map((one) => (one.id === message ? { ...one, name } : one)));

export function moveSaved(id: string, from: number, to: number): void {
  change(id, (all) => {
    const moved = all[from];
    if (!moved || to < 0 || to >= all.length) return all;
    return all.toSpliced(from, 1).toSpliced(to, 0, moved);
  });
}

export function removeSaved(id: string, message: string): void {
  const index = messagesOf(id).findIndex((one) => one.id === message);
  const gone = messagesOf(id)[index];
  if (!gone) return;
  change(id, (all) => all.filter((one) => one.id !== message));
  undoable(t('Deleted the message “{name}”', { name: namedOr(gone.name) }), () =>
    change(id, (all) =>
      all.some((one) => one.id === gone.id) ? all : all.toSpliced(index, 0, gone),
    ),
  );
}
