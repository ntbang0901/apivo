import { render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it } from 'vitest';
import type { ChatView } from '@/engine/api';
import { Asking } from './Asking';
import { useChat } from './store';

const asked = {
  id: 'c1',
  state: {
    questions: [
      { id: 1, tool: { id: 't' }, choices: [{ id: 'no', name: 'Reject', kind: 'rejectOnce' }] },
    ],
  },
} as unknown as ChatView;

const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));

beforeEach(() => useChat.setState({ open: 'c1', view: asked, drafts: {} }));

it('takes the keyboard to saying no when nobody is writing', async () => {
  render(<Asking chat="c1" agent="Codex" />);
  await waitFor(() => expect(screen.getByRole('button', { name: 'Reject' })).toHaveFocus());
});

it.each([
  ['a field elsewhere', <input key="a" />, {}],
  ['a half written message', <textarea key="b" data-chat-input />, { c1: 'half' }],
])('leaves the keyboard in %s', async (_, writing, drafts) => {
  useChat.setState({ drafts });
  render(writing);
  const at = screen.getByRole('textbox');
  at.focus();
  render(<Asking chat="c1" agent="Codex" />);
  await frame();
  await frame();
  expect(at).toHaveFocus();
});
