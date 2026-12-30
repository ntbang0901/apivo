import { beforeEach, describe, expect, it } from 'vitest';
import type { ChatItem } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { deliver } from './asked';
import { useChat } from './store';

const item: ChatItem = { kind: 'request', id: 'r1', name: 'Sign in' };
const request = { prompt: 'Why does this fail?', items: [item] };

beforeEach(() => useChat.setState(useChat.getInitialState(), true));

describe('asking the chat from elsewhere in the app', () => {
  it('sends at once, leaving what was being typed alone', async () => {
    const engine = fakeEngine({
      'chat.start': () => ({ id: 'c1', problem: null }),
      'chat.check': () => [],
      'chat.list': () => [],
    });
    useChat.setState({ agent: 'codex', drafts: { new: 'half a thought' } });

    await deliver(request);

    expect(engine.paramsOf('chat.send')).toEqual([
      { chat: 'c1', text: request.prompt, items: [item], replaceSecrets: false },
    ]);
    expect(useChat.getState().drafts.c1).toBe('half a thought');
  });

  it('leaves it in the field when no agent can take it', async () => {
    const engine = fakeEngine({ 'chat.check': () => [] });
    useChat.setState({ drafts: { new: 'half a thought' } });

    await deliver(request);

    expect(engine.paramsOf('chat.send')).toEqual([]);
    expect(useChat.getState().drafts.new).toBe('half a thought\nWhy does this fail?');
    expect(useChat.getState().attached.new).toEqual([item]);
  });
});
