import { beforeEach, expect, test, vi } from 'vitest';
import type { TerminalInfo, TerminalNews, TerminalPart } from '@/engine/api';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../../tests/engine';
import { opened } from '../../../tests/workspaces';
import { fillWorld } from '../../../tests/world';
import { closeTerminal, openTerminals, startTerminal, useTerminals } from './sessions';

const { confirm, drawn } = vi.hoisted(() => ({
  confirm: vi.fn(async () => true),
  drawn: [] as FakeScreen[],
}));
vi.mock('@/ui/dialogs', () => ({ confirm }));
vi.mock('./screen', () => ({ createScreen: (hooks: Hooks) => new FakeScreen(hooks) }));

interface Hooks {
  onType: (text: string) => void;
  onResize: (size: { cols: number; rows: number }) => void;
}

/** The screen records everything it is given, standing in for xterm, which needs a real browser. */
class FakeScreen {
  did: string[] = [];
  hooks: Hooks;
  constructor(hooks: Hooks) {
    this.hooks = hooks;
    drawn.push(this);
  }
  async write(bytes: Uint8Array, replay: boolean) {
    this.did.push(`${replay ? 'vẽ lại' : 'vẽ'} ${new TextDecoder().decode(bytes)}`);
  }
  paste = (text: string) => this.did.push(`dán ${text}`);
  note = (text: string) => this.did.push(`nhắc ${text}`);
  reset = () => this.did.push('xóa hết');
  focus = () => {};
  hasFocus = () => false;
  dispose = () => this.did.push('bỏ');
}

/** A fake engine: each time the interface asks, it waits until the test sends news. */
function world(known: TerminalInfo[] = []) {
  let count = 0;
  let answer: ((news: TerminalNews) => void) | null = null;
  const engine = fakeEngine({
    'terminal.list': () => known,
    'terminal.start': () => {
      const info = { id: `moi-${++count}`, name: 'zsh', busy: false };
      known.push(info);
      return info;
    },
    'terminal.read': () => new Promise((resolve) => (answer = resolve)),
    'terminal.close': ({ id, force }) =>
      force || !known.find((terminal) => terminal.id === id)?.busy,
  });
  const tell = async (news: Partial<TerminalNews>) => {
    await vi.waitFor(() => expect(answer).not.toBeNull());
    const resolve = answer;
    answer = null;
    resolve?.({ parts: [], gone: [], ...news });
    // The interface only asks again once it has handled this news.
    await vi.waitFor(() =>
      expect(answer !== null || !useTerminals.getState().sessions.length).toBe(true),
    );
  };
  return { ...engine, tell, seen: () => engine.paramsOf('terminal.read').at(-1)?.seen };
}

const part = (id: string, text: string, rest: Partial<TerminalPart> = {}): TerminalPart => ({
  id,
  name: 'zsh',
  data: btoa(text),
  next: text.length,
  lost: false,
  exit: null,
  ...rest,
});

const ids = () => useTerminals.getState().sessions.map(({ id }) => id);

beforeEach(() => {
  fillWorld();
  useSession.setState({ workspace: null });
  useSession.setState({ workspace: opened('w') });
  drawn.length = 0;
  confirm.mockClear();
});

test('opening the first time runs a shell, opening again reuses it', async () => {
  const engine = world();
  await openTerminals();
  await openTerminals();
  expect(ids()).toEqual(['moi-1']);
  expect(useTerminals.getState().active).toBe('moi-1');
  expect(engine.paramsOf('terminal.start')).toHaveLength(1);
});

test('new text goes to the right screen, and the next ask resumes from what was received', async () => {
  const engine = world();
  await openTerminals();
  await startTerminal();
  await engine.tell({ parts: [part('moi-2', 'hai', { next: 30 }), part('moi-1', 'mot')] });
  expect(drawn.map(({ did }) => did)).toEqual([['vẽ mot'], ['vẽ hai']]);
  expect(engine.seen()).toEqual({ 'moi-1': 3, 'moi-2': 30 });
});

test('terminals older than a page reload are redrawn, and new text draws normally', async () => {
  const engine = world([{ id: 'cu', name: 'zsh', busy: false }]);
  await openTerminals();
  expect(engine.paramsOf('terminal.start')).toEqual([]);
  await engine.tell({ parts: [part('cu', 'truoc')] });
  await engine.tell({ parts: [part('cu', 'sau')] });
  expect(drawn[0]?.did).toEqual(['vẽ lại truoc', 'vẽ sau']);
});

test('after losing a stretch the screen is cleared before drawing on', async () => {
  const engine = world();
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', 'cuoi', { lost: true })] });
  expect(drawn[0]?.did).toEqual(['xóa hết', 'vẽ cuoi']);
});

test('fast typing sends in order, gathering keys that arrive meanwhile', async () => {
  let done = () => {};
  const engine = world();
  await openTerminals();
  const answers = fakeEngine({
    'terminal.write': () => new Promise((resolve) => (done = () => resolve(null))),
  });
  for (const key of ['g', 'i', 't']) drawn[0]?.hooks.onType(key);
  await vi.waitFor(() => expect(answers.calls).toHaveLength(1));
  done();
  await vi.waitFor(() => expect(answers.calls).toHaveLength(2));
  done();
  expect(answers.paramsOf('terminal.write').map(({ data }) => data)).toEqual(['g', 'it']);
  expect(engine.paramsOf('terminal.write')).toEqual([]);
});

test('typing exit closes the terminal, and closing the last one closes the panel', async () => {
  const engine = world();
  typeInTerminal('');
  await openTerminals();
  await startTerminal();
  expect(recall('drawer', null)).toBe('terminal');
  await engine.tell({ parts: [part('moi-2', 'tam biet', { exit: 0 })] });
  expect(ids()).toEqual(['moi-1']);
  expect(useTerminals.getState().active).toBe('moi-1');
  expect(engine.paramsOf('terminal.close')).toEqual([{ id: 'moi-2' }]);
  await engine.tell({ gone: ['moi-1'] });
  expect(ids()).toEqual([]);
  // Empty means closed, while `null` means never opened.
  expect(recall('drawer', null)).toBe('');
});

test('a shell that fails right after opening is kept so the error can be read', async () => {
  const engine = world();
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', 'loi cau hinh', { exit: 127 })] });
  expect(ids()).toEqual(['moi-1']);
  expect(drawn[0]?.did.at(-1)).toMatch(/^nhắc .*127/);
});

test('closing a terminal running a command asks first', async () => {
  const engine = world([{ id: 'ban', name: 'zsh', busy: true }]);
  await openTerminals();
  confirm.mockResolvedValueOnce(false);
  await closeTerminal('ban');
  expect(ids()).toEqual(['ban']);
  await closeTerminal('ban');
  expect(ids()).toEqual([]);
  expect(engine.paramsOf('terminal.close').map(({ force }) => force)).toEqual([
    undefined,
    undefined,
    true,
  ]);
});

test('switching workspaces drops the old screens', async () => {
  world();
  await openTerminals();
  useSession.setState({ workspace: opened('khac') });
  expect(ids()).toEqual([]);
  expect(drawn[0]?.did).toEqual(['bỏ']);
});

test('prefills a command into an idle shell without running it', async () => {
  const engine = world();
  typeInTerminal('s1post run \\\n  "Sách"');
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', '$ ')] });
  await vi.waitFor(() => expect(drawn[0]?.did).toEqual(['vẽ $ ', 'dán s1post run "Sách"']));
  expect(engine.paramsOf('terminal.write')).toEqual([]);
});

test('a busy or half-typed shell means typing into a new terminal', async () => {
  const engine = world([{ id: 'ban', name: 'zsh', busy: true }]);
  await openTerminals();
  typeInTerminal('git status');
  await vi.waitFor(() => expect(ids()).toEqual(['ban', 'moi-1']));
  await engine.tell({ parts: [part('moi-1', '$ ')] });
  await vi.waitFor(() => expect(drawn[1]?.did.at(-1)).toBe('dán git status'));

  drawn[1]?.hooks.onType('rm -rf');
  typeInTerminal('git log');
  await vi.waitFor(() => expect(ids()).toEqual(['ban', 'moi-1', 'moi-2']));
  await engine.tell({ parts: [part('moi-2', '$ ')] });
  await vi.waitFor(() => expect(drawn[2]?.did.at(-1)).toBe('dán git log'));
  expect(drawn[0]?.did).toEqual([]);
});
