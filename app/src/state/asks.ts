import { create } from 'zustand';
import type { Ask, AskAbout, AskAnswer } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from './events';
import { useSession } from './session';

/** Where one kind of question the engine awaits an answer to is shown. */
export interface Presenter {
  /** A question showing or queued does nothing. A set-aside one is shown again. */
  show: (ask: Ask) => void;
  /** This question has an answer or nobody is waiting: put it away, without answering for it. */
  hide: (id: number) => void;
}

const presenters = new Map<AskAbout['type'], Presenter>();

export const presentAsks = (type: AskAbout['type'], presenter: Presenter): void => {
  presenters.set(type, presenter);
};

/** Every waiting question of this workspace, including ones the user set aside. */
export const useAsks = create<{ list: Ask[] }>(() => ({ list: [] }));

export const answerAsk = (id: number, answer: AskAnswer): Promise<unknown> =>
  // A cancelled send leaves nothing to answer.
  call('asks.answer', { id, answer }).catch(() => {});

export function showAsks(asks: Ask[]): void {
  for (const ask of asks) presenters.get(ask.about.type)?.show(ask);
}

function take(ask: Ask): void {
  useAsks.setState(({ list }) => ({ list: [...list.filter(({ id }) => id !== ask.id), ask] }));
  showAsks([ask]);
}

function drop(id: number): void {
  const ask = useAsks.getState().list.find((one) => one.id === id);
  useAsks.setState(({ list }) => ({ list: list.filter((one) => one.id !== id) }));
  if (ask) presenters.get(ask.about.type)?.hide(id);
}

/** For a window just opened or reloaded. */
async function read(): Promise<void> {
  const asks = await call('asks.list').catch(() => []);
  for (const ask of asks ?? []) take(ask);
}

onEngine('asked', ({ ask }) => take(ask));
onEngine('askClosed', ({ id }) => drop(id));
onEngine('resync', () => void read());

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  // The old workspace's questions withdraw themselves; here only the dialog is put away.
  for (const { id } of useAsks.getState().list) drop(id);
  if (workspace) void read();
});
