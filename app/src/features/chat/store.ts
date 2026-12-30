import { create } from 'zustand';
import type {
  ChatAgent,
  ChatItem,
  ChatMessage,
  ChatNotice,
  ChatState,
  ChatSummary,
} from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { undoable } from '@/state/undo';
import { toastError } from '@/ui/toast';

export interface Conversation {
  id: string;
  agent: string;
  title: string;
  messages: ChatMessage[];
  state: ChatState;
}

/** Why an agent could not be started for a new conversation. */
export interface Failure {
  agent: string;
  notice: ChatNotice;
  detail: string[];
}

/** The key of what belongs to the conversation not started yet. */
export const NEW = 'new';
const OPEN = 'chat open';
const AGENT = 'chat agent';
const FOLDER = 'chat folder';

interface Store {
  agents: ChatAgent[] | null;
  isLooking: boolean;
  /** Why the last read of agents or of the conversation failed. */
  problem: string | null;
  chats: ChatSummary[];
  /** The conversation on screen; `null` while a new one is being written. */
  open: string | null;
  view: Conversation | null;
  /** Who a new conversation is with. */
  agent: string | null;
  /** The list of agents and what they lack was asked for. */
  isListed: boolean;
  failure: Failure | null;
  isStarting: boolean;
  /** What is typed, attached and put away, by conversation, so switching loses none of it. */
  drafts: Record<string, string>;
  attached: Record<string, ChatItem[]>;
  dropped: Record<string, string[]>;
  /** Folded parts the user opened, which a virtual list would otherwise forget. */
  unfolded: Record<string, boolean>;
}

const EMPTY: Store = {
  agents: null,
  isLooking: false,
  problem: null,
  chats: [],
  open: null,
  view: null,
  agent: null,
  isListed: false,
  failure: null,
  isStarting: false,
  drafts: {},
  attached: {},
  dropped: {},
  unfolded: {},
};

export const useChat = create<Store>(() => EMPTY);

export const keyOf = (state: Pick<Store, 'open'>): string => state.open ?? NEW;

export const setDraft = (text: string): void =>
  useChat.setState((state) => ({ drafts: { ...state.drafts, [keyOf(state)]: text } }));

export const attach = (item: ChatItem): void =>
  useChat.setState((state) => {
    const key = keyOf(state);
    const all = state.attached[key] ?? [];
    if (all.some((one) => one.id === item.id && one.kind === item.kind)) return {};
    return { attached: { ...state.attached, [key]: [...all, item] } };
  });

export const detach = (id: string): void =>
  useChat.setState((state) => {
    const key = keyOf(state);
    const all = (state.attached[key] ?? []).filter((one) => one.id !== id);
    const dropped = [...(state.dropped[key] ?? []), id];
    return {
      attached: { ...state.attached, [key]: all },
      dropped: { ...state.dropped, [key]: dropped },
    };
  });

export const setUnfolded = (key: string, isOpen: boolean): void =>
  useChat.setState(({ unfolded }) => ({ unfolded: { ...unfolded, [key]: isOpen } }));

export async function look(refresh = false): Promise<void> {
  useChat.setState({ isLooking: true });
  const isHere = whileHere();
  try {
    const agents = await call('chat.agents', refresh ? { refresh } : {});
    if (!isHere()) return;
    useChat.setState(({ agent }) => {
      const ready = agents.filter((one) => one.state === 'ready');
      const last = agent ?? recall<string | null>(AGENT, null, 'app');
      const chosen = ready.find((one) => one.id === last) ?? ready[0];
      return { agents, agent: chosen?.id ?? null, problem: null };
    });
  } catch (error) {
    if (isHere()) useChat.setState({ problem: errorMessage(error) });
  } finally {
    useChat.setState({ isLooking: false });
  }
}

export async function install(agent: string): Promise<void> {
  useChat.setState({ isLooking: true });
  try {
    useChat.setState({ agents: await call('chat.install', { agent }) });
    await look();
  } catch (error) {
    toastError(t("Couldn't install the bridge"), error);
  } finally {
    useChat.setState({ isLooking: false });
  }
}

export async function readList(): Promise<void> {
  const isHere = whileHere();
  try {
    const chats = await call('chat.list');
    if (isHere()) useChat.setState({ chats });
  } catch {
    // The list is read again with the next change.
  }
}

let reading = false;
let again = false;

/** Takes what changed since the last read. News arriving during a read is read once more after it. */
export async function read(): Promise<void> {
  if (reading) {
    again = true;
    return;
  }
  reading = true;
  try {
    do {
      again = false;
      await readOnce();
    } while (again);
  } finally {
    reading = false;
  }
}

async function readOnce(): Promise<void> {
  const { open, view } = useChat.getState();
  if (!open) return;
  const isHere = whileHere();
  const known = view?.id === open ? view : null;
  const after = known ? Math.max(0, ...known.messages.map((one) => one.rev)) : 0;
  try {
    const told = await call('chat.read', { chat: open, after });
    if (!isHere() || useChat.getState().open !== open) return;
    const messages = merged(known?.messages ?? [], told.messages);
    useChat.setState({ view: { ...told, messages }, problem: null });
  } catch (error) {
    if (!isHere() || useChat.getState().open !== open) return;
    // Removed in another window.
    if (!known) show(null);
    useChat.setState({ problem: errorMessage(error) });
  }
}

export function merged(known: ChatMessage[], changed: ChatMessage[]): ChatMessage[] {
  if (!changed.length) return known;
  const by = new Map(known.map((one) => [one.seq, one]));
  for (const one of changed) by.set(one.seq, one);
  return [...by.values()].toSorted((a, b) => a.seq - b.seq);
}

export function show(chat: string | null): void {
  remember(OPEN, chat ?? '');
  useChat.setState({ open: chat, view: null, failure: null, isListed: false });
  void read();
}

export const codeFolder = (): string => recall<string>(FOLDER, '');

export function chooseAgent(agent: string): void {
  remember(AGENT, agent, 'app');
  const { view } = useChat.getState();
  // A conversation nothing was said in belongs to the agent chosen before.
  if (view && !view.messages.length) discard(view.id);
  useChat.setState({ agent, failure: null, isListed: false });
}

function discard(chat: string): void {
  show(null);
  void call('chat.remove', { chat }).catch(() => {});
}

let starting: Promise<string | null> | null = null;

/** Starts the agent for a new conversation, moving what was typed into it. */
export function start(): Promise<string | null> {
  const { agent, open } = useChat.getState();
  if (open) return Promise.resolve(open);
  if (!agent) return Promise.resolve(null);
  starting ??= (async () => {
    useChat.setState({ isStarting: true, failure: null });
    const isHere = whileHere();
    try {
      const folder = codeFolder();
      const { id, problem } = await call('chat.start', { agent, ...(folder && { folder }) });
      if (!isHere()) return null;
      if (!id) {
        if (problem) useChat.setState({ failure: { agent, ...problem } });
        return null;
      }
      useChat.setState((state) => ({
        drafts: { ...state.drafts, [id]: state.drafts[NEW] ?? '', [NEW]: '' },
        attached: { ...state.attached, [id]: state.attached[NEW] ?? [], [NEW]: [] },
        dropped: { ...state.dropped, [id]: state.dropped[NEW] ?? [], [NEW]: [] },
      }));
      show(id);
      return id;
    } catch (error) {
      toastError(t("Couldn't start the agent"), error);
      return null;
    } finally {
      useChat.setState({ isStarting: false });
      starting = null;
    }
  })();
  return starting;
}

/** Sends to the conversation on screen, starting one first. `false` when nothing left. */
export async function send(
  text: string,
  items: ChatItem[],
  replaceSecrets = false,
): Promise<boolean> {
  const chat = await start();
  if (!chat) return false;
  const key = chat;
  // Emptied first: the reply can take as long as starting a process.
  useChat.setState((state) => ({
    drafts: { ...state.drafts, [key]: '' },
    attached: { ...state.attached, [key]: [] },
    dropped: { ...state.dropped, [key]: [] },
  }));
  if (await post(chat, text, items, replaceSecrets)) return true;
  useChat.setState((state) => ({
    drafts: { ...state.drafts, [key]: state.drafts[key] || text },
    attached: { ...state.attached, [key]: items },
  }));
  return false;
}

/** Hands a message to the agent of a conversation, telling why when it did not go. */
export async function post(
  chat: string,
  text: string,
  items: ChatItem[],
  replaceSecrets: boolean,
): Promise<boolean> {
  try {
    await call('chat.send', { chat, text, items, replaceSecrets });
    void read();
    void readList();
    return true;
  } catch (error) {
    toastError(t("Couldn't send the message"), error);
    return false;
  }
}

export async function stop(force = false): Promise<void> {
  const chat = useChat.getState().open;
  if (!chat) return;
  try {
    const waiting = await call('chat.stop', { chat, force });
    if (waiting.length) {
      // Messages never sent go back to where they were typed.
      useChat.setState((state) => ({
        drafts: {
          ...state.drafts,
          [chat]: [...waiting, state.drafts[chat]].filter(Boolean).join('\n'),
        },
      }));
    }
    void read();
  } catch (error) {
    toastError(t("Couldn't stop the agent"), error);
  }
}

export function answer(question: number, option: string | undefined): void {
  const chat = useChat.getState().open;
  if (!chat) return;
  void call('chat.answer', { chat, question, ...(option && { option }) })
    .then(read)
    .catch((error) => toastError(t("Couldn't answer the agent"), error));
}

export function unqueue(id: number): void {
  const chat = useChat.getState().open;
  if (chat) void call('chat.unqueue', { chat, id }).then(read, () => {});
}

export async function configure(change: {
  mode?: string;
  setting?: { id: string; value: string };
  folder?: string;
}): Promise<void> {
  if (change.folder !== undefined) remember(FOLDER, change.folder);
  const { view, open } = useChat.getState();
  if (!open || !view) return;
  // An empty conversation is simply started over in the new folder.
  if (change.folder !== undefined && !view.messages.length) {
    discard(open);
    return;
  }
  try {
    await call('chat.configure', { chat: open, ...change });
    await read();
  } catch (error) {
    toastError(t("Couldn't change that"), error);
  }
}

export async function rename(chat: string, title: string): Promise<void> {
  try {
    await call('chat.rename', { chat, title });
    await Promise.all([read(), readList()]);
  } catch (error) {
    toastError(t("Couldn't rename the conversation"), error);
  }
}

export async function remove({ id, title }: ChatSummary): Promise<void> {
  try {
    await call('chat.remove', { chat: id });
    if (useChat.getState().open === id) show(null);
    await readList();
    undoable(t('Removed {name}', { name: title }), async () => {
      await call('chat.restore', { chat: id });
      await readList();
    });
  } catch (error) {
    toastError(t("Couldn't remove the conversation"), error);
  }
}

/** A conversation on the same agent, for one that cannot go on. */
export function startOver(): void {
  const { view } = useChat.getState();
  if (view) useChat.setState({ agent: view.agent });
  show(null);
}

function follow(): void {
  void readList();
  useChat.setState({ open: recall<string>(OPEN, '') || null, view: null });
  void read();
}

onEngine('chatChanged', ({ chat }) => {
  if (chat === useChat.getState().open) void read();
  listSoon();
});
onEngine('resync', () => {
  useChat.setState({ view: null });
  void read();
  void readList();
});

let pending: ReturnType<typeof setTimeout> | undefined;

/** A turn announces itself many times a second; the list only needs it now and then. */
function listSoon(): void {
  if (pending) return;
  pending = setTimeout(() => {
    pending = undefined;
    void readList();
  }, 500);
}

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useChat.setState({ ...EMPTY, agents: useChat.getState().agents });
  if (workspace) follow();
});

/** For the first time the panel shows. */
export function ensureRead(): void {
  const { agents, isLooking, open } = useChat.getState();
  if (agents === null && !isLooking) {
    if (!open) useChat.setState({ open: recall<string>(OPEN, '') || null });
    void read();
    void readList();
    void look();
  }
}
