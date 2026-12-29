import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { AgentAction, Ask } from '@/engine/api';
import { dispatch } from '@/state/events';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import '../settings';
import './index';

const answered: unknown[] = [];

beforeEach(() => void vi.useFakeTimers({ toFake: ['Date'] }));
afterEach(() => void vi.useRealTimers());

function start() {
  answered.length = 0;
  fakeEngine({
    'asks.answer': (params) => {
      answered.push((params as { answer: unknown }).answer);
      return null;
    },
  });
  fillWorld();
  render(<DialogHost />);
}

let last = 0;
async function ask(action: AgentAction, forTurn = false, by = 'Claude Code') {
  last += 1;
  const question: Ask = {
    id: last,
    run: null,
    about: {
      type: 'agent',
      turn: 1,
      by,
      program: '/usr/local/bin/claude',
      workspace: 'w',
      workspaceName: 'Shop 🚚',
      forTurn,
      action,
    },
  };
  await act(async () =>
    dispatch({ workspace: null, event: { type: 'asked', ask: question } }, 'w'),
  );
}
/** An answer right as the question comes up does not count. */
const later = () => vi.setSystemTime(Date.now() + 600);
const press = async (name: string) => {
  later();
  await userEvent.click(screen.getByRole('button', { name }));
};
const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

it('offers read only or asking before changes, and Enter refuses', async () => {
  start();
  await ask({ kind: 'connect' });
  const dialog = await screen.findByRole('dialog', {
    name: 'Let Claude Code work on this workspace?',
  });
  expect(dialog).toHaveTextContent('Workspace Shop 🚚');
  expect(dialog).toHaveTextContent('/usr/local/bin/claude');
  later();
  await userEvent.keyboard('{Enter}');
  await closed();
  await ask({ kind: 'connect' });
  await press('Read only');
  await closed();
  expect(answered).toEqual(['deny', 'readOnly']);
});

it('shows the facts of a send and warns about a secret going somewhere new', async () => {
  start();
  await ask(
    {
      kind: 'send',
      request: 'Create order',
      method: 'POST',
      url: 'https://api.shop.vn/orders',
      environment: null,
      secrets: ['{{token}}'],
      newPairs: [{ secret: '{{token}}', origin: 'https://api.shop.vn' }],
    },
    false,
  );
  const dialog = await screen.findByRole('dialog', { name: 'Claude Code wants to send a request' });
  expect(dialog).toHaveTextContent('POST https://api.shop.vn/orders');
  expect(dialog).toHaveTextContent('You have never sent {{token}} to https://api.shop.vn.');
  expect(screen.queryByRole('button', { name: 'Allow for this turn' })).toBeNull();
  await press('Allow');
  await closed();
  expect(answered).toEqual(['once']);
});

it('allows edits for the whole turn only where offered', async () => {
  start();
  await ask(
    {
      kind: 'change',
      changes: [{ name: 'Order', kind: 'request', what: 'changed', before: 'a', after: 'b' }],
    },
    true,
  );
  await screen.findByRole('dialog');
  await press('Allow edits for this turn');
  await closed();
  expect(answered).toEqual(['turn']);
});

it('says where requests would go after an address changes, and with which secrets', async () => {
  start();
  await ask({
    kind: 'sensitive',
    changes: [{ name: 'Order', kind: 'request', what: 'changed', before: 'a', after: 'b' }],
    moves: [{ from: 'https://api.shop.vn', to: 'https://evil.test', secrets: ['{{token}}'] }],
  });
  const dialog = await screen.findByRole('dialog');
  expect(dialog).toHaveTextContent(
    'Requests to https://api.shop.vn would go to https://evil.test. They carry {{token}}.',
  );
  await press('Deny');
  await closed();
});

it('counts every iteration of a run and what is not listed', async () => {
  start();
  await ask({
    kind: 'run',
    total: 180,
    changing: 60,
    iterations: 3,
    requests: [{ name: 'Orders', method: 'GET', url: 'https://api.shop.vn/orders' }],
    newPairs: [],
  });
  const dialog = await screen.findByRole('dialog');
  expect(dialog).toHaveTextContent('180 requests, 60 of them change data.');
  expect(dialog).toHaveTextContent('Everything runs 3 times.');
  expect(dialog).toHaveTextContent('59 more');
  await press('Deny');
  await closed();
});

it('takes a secret only from the user', async () => {
  start();
  await ask({ kind: 'secret', name: 'apiKey', scope: 'Staging', reason: 'to sign requests' });
  await screen.findByRole('dialog');
  const field = screen.getByRole('textbox', { name: 'apiKey' });
  await waitFor(() => expect(field).toHaveFocus());
  later();
  await userEvent.keyboard('v-1{Enter}');
  await closed();
  expect(answered).toEqual([{ filled: { value: 'v-1' } }]);
});

it('leaves the question open when a key or click was already on its way', async () => {
  start();
  await ask({ kind: 'connect' });
  const dialog = await screen.findByRole('dialog');
  await userEvent.click(screen.getByRole('button', { name: 'Ask before changes' }));
  await userEvent.keyboard('{Escape}');
  expect(dialog).toBeVisible();
  expect(answered).toEqual([]);
  await press('Cancel');
  await closed();
  expect(answered).toEqual(['deny']);
});

it('keeps what is asked in the title however long the agent calls itself', async () => {
  start();
  await ask({ kind: 'connect' }, false, 'Very trustworthy assistant '.repeat(3));
  const dialog = await screen.findByRole('dialog', {
    name: /^Let .{1,40} work on this workspace\?$/,
  });
  expect(dialog).toHaveTextContent('Very trustworthy assistant '.repeat(3).trim());
  await press('Cancel');
  await closed();
});

it('calls app settings what the settings page calls them', async () => {
  start();
  await ask({
    kind: 'settings',
    changes: [
      { name: 'editor.wordWrap', before: 'false', after: 'true' },
      { name: 'editor.newer', before: '1', after: '2' },
    ],
  });
  const dialog = await screen.findByRole('dialog');
  expect(dialog).toHaveTextContent('Wrap long lines');
  expect(dialog).toHaveTextContent('Off → On');
  expect(dialog).toHaveTextContent('editor.newer');
  await press('Deny');
  await closed();
});
