import { create } from 'zustand';
import type {
  ChatAgent,
  ChatItem,
  ChatMessage,
  ChatNotice,
  ChatState,
  ChatSummary,
} from '@/engine/api';
import {
  call,
  callIn,
  currentWorkspace,
  EngineError,
  errorMessage,
  whileHere,
} from '@/engine/client';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { onEngine } from '@/state/events';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { undoable } from '@/state/undo';
import { toastError } from '@/ui/toast';
import { noticeWords } from './words';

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

/** What is typed, attached and put away, by conversation, so switching loses none of it. */
interface Typed {
  drafts: Record<string, string>;
  attached: Record<string, ChatItem[]>;
  dropped: Record<string, string[]>;
  /** Folded parts the user opened, which a virtual list would otherwise forget. */
  unfolded: Record<string, boolean>;
}

interface Store extends Typed {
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
  /** An earlier conversation is on its way to the screen. */
  isOpening: boolean;
  /** The agent whose bridge is being installed. */
  installing: string | null;
  /** The keyboard belongs in the message field as soon as there is one. */
  isFieldWanted: boolean;
}

/** What a workspace just opened starts from. The agents are those of the machine. */
const NOTHING_OPEN = {
  problem: null,
  chats: [],
  open: null,
  view: null,
  isListed: false,
  failure: null,
  isStarting: false,
  isOpening: false,
};

export const useChat = create<Store>(() => ({
  ...NOTHING_OPEN,
  agents: null,
  isLooking: false,
  installing: null,
  isFieldWanted: false,
  agent: null,
  drafts: {},
  attached: {},
  dropped: {},
  unfolded: {},
}));

const changeTyped = keepApart<Typed>(
  () => {
    const { drafts, attached, dropped, unfolded } = useChat.getState();
    return { drafts, attached, dropped, unfolded };
  },
  (typed) => useChat.setState(typed),
);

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

/** Empties the composer of a conversation. */
export const clearTyped = (key: string): void =>
  useChat.setState(({ drafts, attached, dropped }) => ({
    drafts: { ...drafts, [key]: '' },
    attached: { ...attached, [key]: [] },
    dropped: { ...dropped, [key]: [] },
  }));

/** Puts what was not sent back in front of what has been typed since, also while its workspace is away. */
export function giveBack(
  workspace: string | null,
  key: string,
  text: string,
  items: ChatItem[],
): void {
  changeTyped(workspace, (typed) => {
    const since = (typed.attached[key] ?? []).filter(
      (one) => !items.some((item) => item.id === one.id && item.kind === one.kind),
    );
    return {
      ...typed,
      drafts: { ...typed.drafts, [key]: [text, typed.drafts[key]].filter(Boolean).join('\n') },
      attached: { ...typed.attached, [key]: [...items, ...since] },
    };
  });
}

/** Moves what is typed for one conversation into the composer of another. */
function moveTyped(from: string, to: string): void {
  const { drafts, attached, dropped } = useChat.getState();
  clearTyped(from);
  giveBack(currentWorkspace(), to, drafts[from] ?? '', attached[from] ?? []);
  useChat.setState((state) => ({
    dropped: { ...state.dropped, [to]: [...(state.dropped[to] ?? []), ...(dropped[from] ?? [])] },
  }));
}

export const setUnfolded = (key: string, isOpen: boolean): void =>
  useChat.setState(({ unfolded }) => ({ unfolded: { ...unfolded, [key]: isOpen } }));

export async function look(refresh = false): Promise<void> {
  useChat.setState({ isLooking: true });
  try {
    const agents = await call('chat.agents', refresh ? { refresh } : {});
    useChat.setState(({ agent }) => {
      const ready = agents.filter((one) => one.state === 'ready');
      const last = agent ?? recall<string | null>(AGENT, null, 'app');
      const chosen = ready.find((one) => one.id === last) ?? ready[0];
      return { agents, agent: chosen?.id ?? null, problem: null };
    });
  } catch (error) {
    useChat.setState({ problem: errorMessage(error) });
  } finally {
    useChat.setState({ isLooking: false });
  }
}

export async function install(agent: string): Promise<void> {
  if (useChat.getState().installing) return;
  useChat.setState({ installing: agent });
  try {
    useChat.setState({ agents: await call('chat.install', { agent }) });
    await look();
  } catch (error) {
    toastError(t("Couldn't install the bridge"), error);
  } finally {
    useChat.setState({ installing: null });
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
/** What is on screen may be of an engine that is gone, so all of it is read again. */
let isStale = false;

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
  const known = view?.id === open && !isStale ? view : null;
  const after = known ? Math.max(0, ...known.messages.map((one) => one.rev)) : 0;
  try {
    const told = await call('chat.read', { chat: open, after });
    if (!isHere() || useChat.getState().open !== open) return;
    const messages = merged(known?.messages ?? [], told.messages);
    isStale = false;
    useChat.setState({ view: { ...told, messages }, problem: null, isOpening: false });
    const { queue, alive, starting } = told.state;
    // Its process ended before their turn came, so nothing will send them.
    if (queue.length && !alive && !starting) void stop();
  } catch (error) {
    if (!isHere() || useChat.getState().open !== open) return;
    if (error instanceof EngineError && error.code === 'notFound') {
      // Removed in another window. What was typed for it is not.
      moveTyped(open, NEW);
      show(null);
    } else useChat.setState({ problem: errorMessage(error), isOpening: false });
  }
}

export function merged(known: ChatMessage[], changed: ChatMessage[]): ChatMessage[] {
  if (!changed.length) return known;
  const by = new Map(known.map((one) => [one.seq, one]));
  for (const one of changed) by.set(one.seq, one);
  return [...by.values()].toSorted((a, b) => a.seq - b.seq);
}

export function show(chat: string | null): void {
  // A start nobody has written to yet serves the next new conversation just as well.
  if (chat || beginning?.hasMessage) letGo();
  remember(OPEN, chat ?? '');
  useChat.setState({
    open: chat,
    view: null,
    failure: null,
    isListed: false,
    isOpening: chat !== null,
  });
  void read();
}

/** Puts the keyboard in the message field, also when the panel or the agents are still on their way. */
export const wantField = (): void => useChat.setState({ isFieldWanted: true });

/** Opens the conversation left on screen the last time. */
function reopen(): void {
  const open = recall<string>(OPEN, '') || null;
  useChat.setState({ open, view: null, isOpening: open !== null });
}

export const codeFolder = (): string => recall<string>(FOLDER, '');

export function chooseAgent(agent: string): void {
  remember(AGENT, agent, 'app');
  letGo();
  const { view } = useChat.getState();
  // A conversation nothing was said in belongs to the agent chosen before.
  if (view && !view.messages.length) discard(view.id);
  useChat.setState({ agent, failure: null, isListed: false });
}

function discard(chat: string): void {
  show(null);
  void call('chat.remove', { chat }).catch(() => {});
}

/** The process being started for a conversation that does not exist yet. */
interface Beginning {
  /** The conversation is wanted wherever the user goes meanwhile. */
  hasMessage: boolean;
  id: Promise<string | null>;
}

let beginning: Beginning | null = null;

function letGo(): void {
  beginning = null;
  useChat.setState({ isStarting: false });
}

/** Starts the agent for a new conversation, moving what was typed into it. */
export function start(hasMessage = false): Promise<string | null> {
  const { agent, open } = useChat.getState();
  if (open) return Promise.resolve(open);
  if (!agent) return Promise.resolve(null);
  if (!beginning) {
    const mine: Beginning = { hasMessage, id: Promise.resolve(null) };
    beginning = mine;
    mine.id = begin(agent, mine);
  }
  beginning.hasMessage ||= hasMessage;
  return beginning.id;
}

async function begin(agent: string, mine: Beginning): Promise<string | null> {
  useChat.setState({ isStarting: true, failure: null });
  const workspace = currentWorkspace();
  try {
    const folder = codeFolder();
    const given = { agent, ...(folder && { folder }) };
    const { id, problem } = await callIn(workspace, 'chat.start', given);
    if (beginning === mine) {
      letGo();
      if (id) {
        moveTyped(NEW, id);
        show(id);
        // There is nothing in it yet, so what a new one shows stays.
        useChat.setState({ isOpening: false });
      } else if (problem) useChat.setState({ failure: { agent, ...problem } });
    } else if (!mine.hasMessage) {
      // The user has gone elsewhere, and nothing was said in it.
      if (id) void callIn(workspace, 'chat.remove', { chat: id }).catch(() => {});
    } else if (problem) {
      const { agents } = useChat.getState();
      const name = agents?.find((one) => one.id === agent)?.name ?? agent;
      toastError(t("Couldn't send the message"), new Error(noticeWords(problem.notice, name)));
    }
    return id;
  } catch (error) {
    if (beginning === mine) {
      letGo();
      toastError(t("Couldn't start the agent"), error);
    }
    return null;
  }
}

export async function stop(force = false): Promise<void> {
  const chat = useChat.getState().open;
  if (!chat) return;
  const workspace = currentWorkspace();
  try {
    const waiting = await call('chat.stop', { chat, force });
    if (waiting?.length) {
      const text = waiting.map((one) => one.text).join('\n');
      const items = waiting.flatMap((one) => one.items);
      giveBack(workspace, chat, text, items);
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
  if (change.folder !== undefined) {
    remember(FOLDER, change.folder);
    // One already under way is in the folder before.
    if (!beginning?.hasMessage) letGo();
  }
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
  reopen();
  void read();
}

onEngine('chatChanged', ({ chat }) => {
  if (chat === useChat.getState().open) void read();
  listSoon();
});
onEngine('resync', () => {
  isStale = true;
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
  letGo();
  useChat.setState(NOTHING_OPEN);
  if (workspace) follow();
});

/** For the first time the panel shows. */
export function ensureRead(): void {
  const { agents, isLooking, open } = useChat.getState();
  if (agents === null && !isLooking) {
    if (!open) reopen();
    void read();
    void readList();
    void look();
  }
}
