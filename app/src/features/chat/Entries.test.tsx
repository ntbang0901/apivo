import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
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

it('counts what was done apart from what was turned down', () => {
  const call = (id: string, status: string): ToolLine => ({
    id,
    name: 'mcp__apivo__send_request',
    status,
  });
  const sent = [call('a', 'completed'), call('b', 'completed')];
  const refused = [call('c', 'failed'), call('d', 'failed')];
  const { rerender } = render(<Tools calls={[...sent, ...refused]} id="a" />);
  expect(screen.getByRole('button')).toHaveTextContent('Sent 2 requests, 2 failed');
  rerender(<Tools calls={refused} id="a" />);
  expect(screen.getByRole('button')).toHaveTextContent('2 failed');
});

it('offers a new chat too when the agent only says it failed to open the old one', () => {
  const given = {
    entry: { notice: 'refused' as const, detail: ['Internal error'] },
    agent: { name: 'OpenCode', signIn: '' },
    retry: async () => {},
  };
  const { rerender } = render(<Notice {...given} />);
  expect(screen.queryByRole('button', { name: 'Continue in a new chat' })).toBeNull();
  rerender(<Notice {...given} isStuck />);
  expect(screen.getByRole('button', { name: 'Restart' })).toBeVisible();
  expect(screen.getByRole('button', { name: 'Continue in a new chat' })).toBeVisible();
});

it.each([
  ['lays out JSON written on one line', '{"total":1,"items":[]}', /^\{\n {2}"total": 1,/],
  [
    'leaves a number too long to read exactly as it came',
    '{"id":12345678901234567890}',
    /^\{"id":12345678901234567890\}$/,
  ],
])('%s', async (what, output, shown) => {
  const call: ToolLine = { id: 't', title: 'Look', status: 'completed', output };
  render(<Tools calls={[call]} id={what} />);
  await userEvent.click(screen.getByRole('button', { name: 'Details of Look' }));
  expect(document.querySelector('pre')?.textContent).toMatch(shown);
});
