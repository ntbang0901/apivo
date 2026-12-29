import { create } from 'zustand';
import type { TerminalInfo, TerminalPart } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useTyping } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { confirm } from '@/ui/dialogs';
import { returnFocus } from './focus';
import type { createScreen, Screen, Size } from './screen';

export interface Session {
  id: string;
  name: string;
  screen: Screen;
  /** `null` when the shell was running before this page opened. */
  startedAt: number | null;
  /** The user typed something without pressing Enter. */
  hasDraft: boolean;
  /** Done once the shell printed its prompt and waits for a command. */
  ready: Promise<void>;
  heard: () => void;
}

export const useTerminals = create<{
  sessions: Session[];
  active: string | null;
  /** Why the terminal could not open. */
  problem: string | null;
}>(() => ({ sessions: [], active: null, problem: null }));

/** A shell silent this long is taken to have finished its prompt. */
const QUIET = 150;
/**
 * A shell exiting with an error sooner than this failed from its configuration, not because the user exited.
 */
const STILLBORN = 2000;
const RETRY = 1000;

/** The running read loop. Opening another workspace or closing every terminal stops the old one. */
let reading: { opened: Promise<void> } | null = null;
/** Before the first terminal. */
let draw!: typeof createScreen;
let size: Size = { cols: 80, rows: 24 };

const list = () => useTerminals.getState().sessions;
const find = (id: string | null) => list().find((session) => session.id === id);
export const activeTerminal = (): Session | undefined => find(useTerminals.getState().active);

/** Done once there is at least one terminal, or it is known why none can open. */
export function openTerminals(): Promise<void> {
  if (reading) return reading.opened;
  const run = { opened: Promise.resolve() };
  reading = run;
  run.opened = open(run);
  return run.opened;
}

async function open(run: NonNullable<typeof reading>): Promise<void> {
  useTerminals.setState({ problem: null });
  try {
    const [module, known] = await Promise.all([import('./screen'), call('terminal.list')]);
    if (reading !== run) return;
    draw = module.createScreen;
    for (const info of known) add(info, null);
    if (!known.length) await startTerminal();
    void follow(run);
  } catch (error) {
    if (reading !== run) return;
    reading = null;
    useTerminals.setState({ problem: errorMessage(error) });
  }
}

export async function startTerminal(): Promise<Session> {
  const info = await call('terminal.start', size);
  const session = add(info, Date.now());
  useTerminals.setState({ active: info.id });
  return session;
}

function add({ id, name }: Pick<TerminalInfo, 'id' | 'name'>, startedAt: number | null): Session {
  const known = find(id);
  if (known) return known;
  const type = oneAtATime<string>(
    (waiting, next) => waiting + next,
    (data) => call('terminal.write', { id, data }),
  );
  const resize = oneAtATime<Size>(
    (_, next) => next,
    (next) => call('terminal.resize', { id, ...next }),
  );
  let settle = () => {};
  let timer: number | undefined;
  const session: Session = {
    id,
    name,
    startedAt,
    hasDraft: false,
    ready: startedAt === null ? Promise.resolve() : new Promise((resolve) => (settle = resolve)),
    heard: () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(settle, QUIET);
    },
    screen: draw({
      onType(text) {
        session.hasDraft = !text.endsWith('\r');
        type(text);
      },
      onResize(next) {
        size = next;
        resize(next);
      },
    }),
  };
  useTerminals.setState(({ sessions, active }) => ({
    sessions: [...sessions, session],
    active: active ?? id,
  }));
  return session;
}

/** Sends one at a time, gathering what arrives meanwhile, so nothing is reordered. */
function oneAtATime<T>(merge: (waiting: T, next: T) => T, send: (value: T) => Promise<unknown>) {
  let waiting: { value: T } | null = null;
  let isSending = false;
  return async (next: T) => {
    waiting = { value: waiting ? merge(waiting.value, next) : next };
    if (isSending) return;
    isSending = true;
    while (waiting) {
      const { value } = waiting as { value: T };
      waiting = null;
      // A shell just exited takes nothing more, and the screen shows that.
      await send(value).catch(() => {});
    }
    isSending = false;
  };
}

async function follow(run: NonNullable<typeof reading>): Promise<void> {
  const seen: Record<string, number> = {};
  while (reading === run) {
    const news = await call('terminal.read', { seen }).catch(() => null);
    if (reading !== run) return;
    if (!news) {
      await new Promise((resolve) => window.setTimeout(resolve, RETRY));
      continue;
    }
    for (const id of news.gone) {
      delete seen[id];
      remove(id);
    }
    // Asks again only after drawing: a command printing faster than drawing waits in the engine.
    await Promise.all(
      news.parts.map(async (part) => {
        const isFirst = !(part.id in seen);
        seen[part.id] = part.next;
        await show(part, isFirst);
      }),
    );
  }
}

async function show(part: TerminalPart, isFirst: boolean): Promise<void> {
  const session = add(part, null);
  if (part.lost) session.screen.reset();
  if (part.data) {
    const bytes = Uint8Array.from(atob(part.data), (character) => character.charCodeAt(0));
    await session.screen.write(bytes, isFirst && session.startedAt === null);
    session.heard();
  }
  if (part.exit === null) return;
  const { startedAt } = session;
  const isStillborn = startedAt !== null && Date.now() - startedAt < STILLBORN;
  if (part.exit !== 0 && isStillborn) {
    session.screen.note(
      t('The shell exited right away with code {code}. Check your shell configuration file.', {
        code: part.exit,
      }),
    );
    return;
  }
  void call('terminal.close', { id: part.id }).catch(() => {});
  remove(part.id);
}

export async function closeTerminal(id: string): Promise<void> {
  if (!(await call('terminal.close', { id }))) {
    const agreed = await confirm({
      title: t('Stop the running command?'),
      message: t('A command is still running in this terminal. Closing the terminal will stop it.'),
      confirmLabel: t('Stop and close'),
      danger: true,
    });
    if (!agreed) return;
    await call('terminal.close', { id, force: true });
  }
  remove(id);
}

function remove(id: string): void {
  const { sessions, active } = useTerminals.getState();
  const at = sessions.findIndex((session) => session.id === id);
  const closed = sessions[at];
  if (!closed) return;
  const hadFocus = closed.screen.hasFocus();
  closed.screen.dispose();
  const left = sessions.filter((session) => session.id !== id);
  const neighbour = left[Math.min(at, left.length - 1)];
  useTerminals.setState({
    sessions: left,
    active: active === id ? (neighbour?.id ?? null) : active,
  });
  if (neighbour) {
    if (hadFocus) neighbour.screen.focus();
    return;
  }
  reading = null;
  if (recall('drawer', null) === 'terminal') showArea('drawer', null);
  if (hadFocus) returnFocus();
}

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  reading = null;
  for (const { screen } of list()) screen.dispose();
  useTerminals.setState({ sessions: [], active: null, problem: null });
});

/** Types the waiting command into an idle shell, or opens a new one. */
async function typeWaiting(): Promise<void> {
  if (!useTyping.getState().command) return;
  await openTerminals();
  const known = await call('terminal.list').catch(() => []);
  const active = activeTerminal();
  const isFree = known.some(({ id, busy }) => id === active?.id && !busy) && !active?.hasDraft;
  const session = isFree && active ? active : await startTerminal();
  await session.ready;
  const { command } = useTyping.getState();
  if (!command) return;
  useTyping.setState({ command: '' });
  session.hasDraft = true;
  session.screen.paste(command);
  session.screen.focus();
}
useTyping.subscribe(({ command }) => {
  if (command)
    typeWaiting().catch((error) => useTerminals.setState({ problem: errorMessage(error) }));
});
