import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { AgentActivity, AgentStepView, AgentTurnView, AgentWorking } from '@/engine/api';
import { dispatch } from '@/state/events';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { fillWorld } from '../../../tests/world';
import { useAgents } from '../parts/agentState';
import { Activity } from './Activity';
import { AgentStatus } from './parts';
import './index';

const step = (id: number, change: Partial<AgentStepView> = {}): AgentStepView => ({
  id,
  kind: 'edit',
  item: `gone-${id}`,
  name: `Order ${id}`,
  done: true,
  state: '',
  parts: [],
  method: null,
  url: null,
  status: null,
  ...change,
});
const turn = (id: number, change: Partial<AgentTurnView> = {}): AgentTurnView => ({
  id,
  by: 'Claude Code',
  program: '/usr/local/bin/claude',
  startedAt: Date.now(),
  lastAt: Date.now(),
  undone: false,
  steps: [step(id * 100)],
  ...change,
});
const working = (change: Partial<AgentWorking> = {}): AgentWorking => ({
  session: 'one',
  by: 'Claude Code',
  tool: 'edit',
  about: 'Get orders',
  item: null,
  waiting: false,
  ...change,
});

function start(
  read: () => AgentActivity | Promise<AgentActivity>,
  more: Parameters<typeof fakeEngine>[0] = {},
) {
  useAgents.setState(useAgents.getInitialState(), true);
  fakeEngine({
    'agent.activity': read,
    'agent.touched': () => [],
    'agent.scripts': () => [],
    ...more,
  });
  fillWorld();
  moveTo('w');
  render(
    <>
      <Activity />
      <footer>
        <button type="button">Console</button>
        <AgentStatus />
      </footer>
      <ToastHost />
    </>,
  );
}
const announce = () =>
  act(async () => dispatch({ workspace: null, event: { type: 'agentChanged' } }, 'w'));

it('says why the list cannot be read and reads it again', async () => {
  let isBroken = true;
  start(() => {
    if (isBroken) throw new Error('the journal is locked');
    return { turns: [turn(1)], working: [] };
  });
  expect(await screen.findByText('The journal is locked')).toBeVisible();
  expect(screen.queryByText('No agent has changed anything here')).toBeNull();
  isBroken = false;
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(await screen.findByText('Edited Order 100')).toBeVisible();
});

it('shows the last answer when an older one is slower', async () => {
  const answers: ((given: AgentActivity) => void)[] = [];
  start(() => new Promise((done) => answers.push(done)));
  await waitFor(() => expect(answers.length).toBeGreaterThan(0));
  const before = answers.length;
  await announce();
  expect(answers).toHaveLength(before + 1);
  await act(async () => answers[before]?.({ turns: [turn(1)], working: [] }));
  await act(async () => {
    for (const late of answers.slice(0, before)) late({ turns: [], working: [working()] });
  });
  expect(useAgents.getState()).toMatchObject({ working: [], turns: [{ id: 1 }] });
});

it('names several agents at work and stops the one chosen', async () => {
  const stopped: unknown[] = [];
  const both = [
    working(),
    working({ tool: 'read' }),
    working({ session: 'two', by: 'Codex', waiting: true }),
  ];
  start(() => ({ turns: [turn(1)], working: both }), {
    'agent.stop': (params) => {
      stopped.push(params);
      return null;
    },
  });
  const [bar] = await screen.findAllByText('2 agents are working');
  expect(bar).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Stop' }));
  await userEvent.click(
    await screen.findByRole('menuitem', { name: 'Codex is waiting for your answer' }),
  );
  await waitFor(() => expect(stopped).toEqual([{ session: 'two' }]));
});

it('keeps the keyboard on Stop when agents finish, and says the same in both places', async () => {
  let now = [working(), working({ session: 'two', by: 'Codex' })];
  start(() => ({ turns: [turn(1)], working: now }));
  expect(await screen.findAllByText('2 agents are working')).toHaveLength(2);
  const stop = () => screen.getByRole('button', { name: 'Stop' });
  stop().focus();
  now = [working()];
  await announce();
  expect(screen.getAllByText('Claude Code is editing Get orders')).toHaveLength(2);
  expect(stop()).toHaveFocus();
  now = [];
  await announce();
  expect(await screen.findByText('No agent is working')).toBeVisible();
  expect(screen.queryByText('Claude Code is editing Get orders')).toBeNull();
  expect(stop()).toHaveFocus();
});

it('stops saying an agent waits for an answer as soon as it was given', async () => {
  let now = [working({ waiting: true })];
  start(() => ({ turns: [turn(1)], working: now }));
  expect(await screen.findAllByText('Claude Code is waiting for your answer')).toHaveLength(2);
  now = [];
  await announce();
  expect(screen.queryByText('Claude Code is waiting for your answer')).toBeNull();
});

it('keeps the bar and its Stop button in place while nobody works', async () => {
  start(() => ({ turns: [turn(1)], working: [] }));
  expect(await screen.findByText('No agent is working')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Stop' })).toHaveAttribute('aria-disabled', 'true');
  expect(screen.queryByRole('button', { name: 'Stop the agent' })).toBeNull();
});

it('moves the keyboard from Undo to what is left to choose, then to the turn', async () => {
  let steps = [step(1, { name: 'Mine now' }), step(2)];
  let undone = false;
  start(() => ({ turns: [turn(1, { steps, undone })], working: [] }), {
    'agent.undo': () => {
      undone = true;
      steps = [
        step(1, { name: 'Mine now', state: 'conflict', parts: ['name'] }),
        step(2, { state: 'undone' }),
      ];
      return {
        undone: 1,
        needsChoice: [{ step: 1, name: 'Mine now', parts: ['name'] }],
        kept: [],
        sent: [],
      };
    },
    'agent.resolve': () => {
      steps = [step(1, { name: 'Mine now', state: 'kept' }), step(2, { state: 'undone' })];
      return null;
    },
  });
  const undo = await screen.findByRole('button', { name: 'Undo turn' });
  undo.focus();
  await userEvent.keyboard('{Enter}');
  const choice = await screen.findByRole('group', { name: /You also changed name/ });
  await waitFor(() => expect(choice).toHaveFocus());
  expect(screen.getByText('1 change needs your choice.')).toBeVisible();
  within(choice).getByRole('button', { name: 'Keep mine' }).focus();
  await userEvent.keyboard('{Enter}');
  expect(await screen.findByText('Left as it is')).toBeVisible();
  await waitFor(() => expect(screen.getByRole('region', { name: /Claude Code/ })).toHaveFocus());
});

it('folds away the start of a long turn and pages through many turns', async () => {
  const long = Array.from({ length: 40 }, (_, at) => step(at + 1));
  const turns = [
    turn(90, { steps: long }),
    ...Array.from({ length: 30 }, (_, at) => turn(at + 1, { steps: [step(900 + at)] })),
  ];
  start(() => ({ turns, working: [] }));
  expect(await screen.findByText('Edited Order 40')).toBeVisible();
  expect(screen.queryByText('Edited Order 28')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Show 28 earlier' }));
  expect(screen.getByText('Edited Order 1')).toBeVisible();
  const compare = screen.getAllByRole('button', { name: /^Compare before and after/ });
  expect(compare[0]).toHaveFocus();
  expect(screen.queryByText('Edited Order 929')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Show 11 more' }));
  expect(screen.getByText('Edited Order 929')).toBeVisible();
  expect(document.activeElement).toHaveTextContent('Edited Order 919');
});

it('says which day a turn was, and that a send got no response', async () => {
  const yesterday = Date.now() - 86_400_000;
  const failed = step(1, { kind: 'send', method: 'POST', url: 'https://api.shop.vn/orders' });
  start(() => ({ turns: [turn(1, { startedAt: yesterday, steps: [failed] })], working: [] }));
  expect(await screen.findByText(/yesterday$/)).toBeVisible();
  expect(screen.getByText('No response')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Undo turn' })).toBeNull();
});
