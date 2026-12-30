import { render, screen } from '@testing-library/react';
import { beforeEach, expect, it } from 'vitest';
import type { AgentActivity, ToolLine } from '@/engine/api';
import { useAgents } from '@/features/parts/agentState';
import { Notice, Tools, TurnEnd } from './Entries';

const end = { type: 'end', stop: 'done', turn: 4, changed: 2 } as const;

beforeEach(() => useAgents.setState(useAgents.getInitialState(), true));

it('offers to undo only a turn that is still kept', () => {
  const turns = [{ id: 4, steps: [], undone: false }] as unknown as AgentActivity['turns'];
  useAgents.setState({ isRead: true, turns });
  const { rerender } = render(<TurnEnd entry={end} isTold={false} />);
  expect(screen.getByRole('button', { name: 'Undo turn' })).toBeVisible();

  useAgents.setState({ turns: [] });
  rerender(<TurnEnd entry={end} isTold={false} />);
  expect(screen.getByText('Changed 2 items')).toBeVisible();
  expect(screen.queryByRole('button')).toBeNull();
});

it('does not say again that the turn failed right under why', () => {
  const failed = { ...end, stop: 'failed', turn: null, changed: 0 } as const;
  const { rerender } = render(<TurnEnd entry={failed} isTold={false} />);
  expect(screen.getByText("The turn didn't finish")).toBeVisible();
  rerender(<TurnEnd entry={failed} isTold />);
  expect(screen.queryByText("The turn didn't finish")).toBeNull();
});

it('shows a call as neither done nor under way when the agent never said', () => {
  const call: ToolLine = { id: 't', title: 'Look' };
  const { rerender } = render(<Tools calls={[call]} id="a" />);
  expect(screen.queryByRole('img')).toBeNull();
  expect(document.querySelector('[class*="spin"]')).toBeNull();
  rerender(<Tools calls={[{ ...call, status: 'completed' }]} id="a" />);
  expect(screen.getByRole('img', { name: 'Done' })).toBeVisible();
});

it('offers a new chat too when the agent only says it failed to open the old one', () => {
  const given = {
    entry: { notice: 'refused' as const, detail: ['Internal error'] },
    agent: { name: 'OpenCode', signIn: '' },
    retry: () => {},
  };
  const { rerender } = render(<Notice {...given} />);
  expect(screen.queryByRole('button', { name: 'Continue in a new chat' })).toBeNull();
  rerender(<Notice {...given} isStuck />);
  expect(screen.getByRole('button', { name: 'Restart' })).toBeVisible();
  expect(screen.getByRole('button', { name: 'Continue in a new chat' })).toBeVisible();
});
