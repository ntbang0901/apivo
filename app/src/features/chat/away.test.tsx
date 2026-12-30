import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { ChatView } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import './away';

const asking = {
  id: 'c1',
  agent: 'codex',
  title: '',
  messages: [],
  state: {
    questions: [
      {
        id: 7,
        tool: { id: 't', kind: 'execute', input: { command: 'rm file' } },
        choices: [{ id: 'no', name: 'Reject\u202E', kind: 'rejectOnce' }],
      },
    ],
  },
} as unknown as ChatView;

const chats = [{ id: 'c1', agent: 'codex', title: 'Clean up', updatedAt: 0, running: true }];

function open(answers: Parameters<typeof fakeEngine>[0] = {}) {
  const engine = fakeEngine({
    'chat.list': () => chats,
    'chat.read': () => asking,
    ...answers,
  });
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

it('a window just opened shows the question an agent is already waiting on', async () => {
  open();
  act(() => moveTo('shop'));
  expect(await screen.findByRole('dialog')).toHaveTextContent('rm file');
  expect(screen.getByRole('button', { name: 'Reject⟨U+202E⟩' })).toBeVisible();
});

it('a question goes away with its workspace', async () => {
  const engine = open();
  act(() => moveTo('office'));
  await screen.findByRole('dialog');
  fakeEngine({ 'chat.list': () => [] });
  act(() => moveTo('bank'));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(engine.paramsOf('chat.answer')).toEqual([]);
});

it('an answer that did not get through is said', async () => {
  open({
    'chat.answer': () => {
      throw new Error('no answer');
    },
  });
  act(() => moveTo('home'));
  await screen.findByRole('dialog');
  await userEvent.click(screen.getByRole('button', { name: /Reject/ }));
  expect(await screen.findAllByText("Couldn't answer the agent")).not.toHaveLength(0);
});
