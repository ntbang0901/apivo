import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ChatAgent, ChatItem, ChatQueued, ChatState, ChatView } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { deliver, say } from './sending';
import { chooseAgent, configure, read, setDraft, show, start, stop, useChat } from './store';

const item: ChatItem = { kind: 'request', id: 'r1', name: 'Sign in' };
const request = { prompt: 'Why does this fail?', items: [item] };
const queued = (text: string): ChatQueued => ({ id: 1, text, items: [item] });

function view(id: string, state: Partial<ChatState> = {}): ChatView {
  return {
    id,
    agent: 'codex',
    title: '',
    messages: [],
    state: {
      running: false,
      starting: false,
      stoppingSince: null,
      queue: [],
      questions: [],
      modes: null,
      settings: [],
      commands: [],
      usage: null,
      alive: true,
      readOnly: false,
      folder: null,
      ...state,
    },
  };
}

/** An agent slow to start, until `up` is called. */
function slowStart() {
  const ups: ((id: string) => void)[] = [];
  const engine = fakeEngine({
    'chat.start': () => new Promise((resolve) => ups.push((id) => resolve({ id, problem: null }))),
    'chat.check': () => [],
    'chat.list': () => [],
    'chat.read': ({ chat }) => view(chat),
  });
  return { engine, up: (id: string) => ups.shift()?.(id) };
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  fakeEngine({ 'chat.list': () => [] });
  moveTo('shop');
  useChat.setState({ ...useChat.getInitialState(), agent: 'codex' }, true);
  chooseAgent('codex');
});

describe('sending', () => {
  it('sends once however often Enter is pressed, and keeps what is typed meanwhile', async () => {
    const { engine, up } = slowStart();
    setDraft('First');
    const sent = say([]);
    void say([]);
    setDraft('Second thought');
    up('c1');
    await sent;

    expect(engine.paramsOf('chat.start')).toHaveLength(1);
    expect(engine.paramsOf('chat.send').map(({ text }) => text)).toEqual(['First']);
    expect(useChat.getState().drafts.c1).toBe('Second thought');
  });

  it('sends nothing while it is not known whether a secret is in it', async () => {
    const engine = fakeEngine({
      'chat.start': () => ({ id: 'c1', problem: null }),
      'chat.check': () => {
        throw new Error('no answer');
      },
      'chat.read': ({ chat }) => view(chat),
      'chat.list': () => [],
    });
    setDraft('My key is made-up');
    await say([item]);

    expect(engine.paramsOf('chat.send')).toEqual([]);
    expect(useChat.getState().drafts.c1).toBe('My key is made-up');
    expect(useChat.getState().attached.c1).toEqual([item]);
  });

  it('goes to the agent it was written to, without taking the user back there', async () => {
    const { engine, up } = slowStart();
    setDraft('First');
    const sent = say([]);
    show('c0');
    await settle();
    up('c1');
    await sent;

    expect(engine.paramsOf('chat.send').map(({ chat }) => chat)).toEqual(['c1']);
    expect(engine.paramsOf('chat.remove')).toEqual([]);
    expect(useChat.getState().open).toBe('c0');
  });
});

describe('a start nobody waits for any more', () => {
  it('is let go when another agent is chosen', async () => {
    const { engine, up } = slowStart();
    const first = start();
    chooseAgent('gemini');
    const second = start();
    up('c1');
    await first;
    expect(useChat.getState().open).toBeNull();
    expect(engine.paramsOf('chat.remove')).toEqual([{ chat: 'c1' }]);
    up('c2');
    await second;
    expect(engine.paramsOf('chat.start').map(({ agent }) => agent)).toEqual(['codex', 'gemini']);
    expect(useChat.getState().open).toBe('c2');
  });

  it('is let go when another code folder is chosen', async () => {
    const { engine, up } = slowStart();
    const first = start();
    await configure({ folder: '/code' });
    void start();
    up('c1');
    await first;
    expect(engine.paramsOf('chat.remove')).toEqual([{ chat: 'c1' }]);
    expect(engine.paramsOf('chat.start')[1]).toEqual({ agent: 'codex', folder: '/code' });
  });

  it('does not replace an earlier conversation opened meanwhile', async () => {
    const { engine, up } = slowStart();
    const begun = start();
    show('c0');
    up('c1');
    await begun;
    expect(useChat.getState().open).toBe('c0');
    expect(engine.paramsOf('chat.remove')).toEqual([{ chat: 'c1' }]);
  });
});

describe('switching workspace', () => {
  it('keeps what was typed there and the agent in use', async () => {
    slowStart();
    const agents = [{ id: 'codex', name: 'Codex', state: 'ready' }] as ChatAgent[];
    useChat.setState({ agents });
    setDraft('For the shop');
    moveTo('bank');
    expect(useChat.getState()).toMatchObject({ agents, agent: 'codex', drafts: {} });
    moveTo('shop');
    expect(useChat.getState().drafts.new).toBe('For the shop');
  });

  it('gives a message back in the workspace it was written in', async () => {
    const { engine, up } = slowStart();
    engine.calls.length = 0;
    setDraft('For the shop');
    const sent = say([]);
    moveTo('bank');
    show(null);
    setDraft('For the bank');
    const other = say([]);
    up('');
    await sent;
    expect(useChat.getState().drafts.new).toBe('');
    up('c2');
    await other;
    const [only] = engine.calls.filter(({ method }) => method === 'chat.send');
    expect(only).toMatchObject({ workspace: 'bank', params: { chat: 'c2', text: 'For the bank' } });
    moveTo('shop');
    expect(useChat.getState().drafts.new).toBe('For the shop');
  });
});

describe('messages that were waiting', () => {
  it('come back with what was attached when the agent is stopped', async () => {
    fakeEngine({ 'chat.stop': () => [queued('Second')], 'chat.read': () => view('c1') });
    show('c1');
    setDraft('Third');
    await stop();
    expect(useChat.getState().drafts.c1).toBe('Second\nThird');
    expect(useChat.getState().attached.c1).toEqual([item]);
  });

  it('come back by themselves when the agent is gone', async () => {
    let left = [queued('Second')];
    fakeEngine({
      'chat.stop': () => {
        const given = left;
        left = [];
        return given;
      },
      'chat.read': () => view('c1', { alive: false, queue: left }),
    });
    show('c1');
    await vi.waitFor(() => expect(useChat.getState().drafts.c1).toBe('Second'));
  });
});

describe('a conversation that cannot be read', () => {
  const failing = (error: Error) =>
    fakeEngine({
      'chat.read': () => {
        throw error;
      },
    });

  it('stays open while the engine does not answer', async () => {
    failing(new Error('no answer'));
    show('c1');
    await read();
    await settle();
    expect(useChat.getState()).toMatchObject({ open: 'c1', problem: 'No answer' });
  });

  it('is left when it was removed elsewhere, taking what was typed along', async () => {
    failing(new EngineError({ code: 'notFound', message: 'gone', detail: null }));
    useChat.setState({ drafts: { c1: 'half a thought' } });
    show('c1');
    await vi.waitFor(() => expect(useChat.getState().open).toBeNull());
    expect(useChat.getState().drafts.new).toBe('half a thought');
  });
});

describe('asking the chat from elsewhere in the app', () => {
  it('sends at once, leaving what was being typed alone', async () => {
    const engine = fakeEngine({
      'chat.start': () => ({ id: 'c1', problem: null }),
      'chat.check': () => [],
      'chat.list': () => [],
    });
    setDraft('half a thought');

    await deliver(request);

    expect(engine.paramsOf('chat.send')).toEqual([
      { chat: 'c1', text: request.prompt, items: [item], replaceSecrets: false },
    ]);
    expect(useChat.getState().drafts.c1).toBe('half a thought');
  });

  it('leaves it in the field when no agent can take it', async () => {
    const engine = fakeEngine({ 'chat.check': () => [] });
    useChat.setState({ agent: null, drafts: { new: 'half a thought' } });

    await deliver(request);

    expect(engine.paramsOf('chat.send')).toEqual([]);
    expect(useChat.getState().drafts.new).toBe('Why does this fail?\nhalf a thought');
    expect(useChat.getState().attached.new).toEqual([item]);
  });
});
