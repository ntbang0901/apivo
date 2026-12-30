import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { KeyInfo, NewKey, ServerView } from '@/engine/api';
import { platform } from '@/platform';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Keys } from './Keys';
import { revokeChosen } from './keyActions';
import { dayOf } from './words';

const DAY = 86_400_000;

const server: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test/',
  pin: null,
  account: { id: 'an', login: 'an', name: 'An' },
  workspaces: [],
};
const key = (more: Partial<KeyInfo>): KeyInfo => ({
  id: 'k',
  name: 'pipeline',
  hint: 'wxyz',
  account: 'an',
  accountName: 'An',
  service: false,
  limits: {},
  createdAt: 0,
  expiresAt: null,
  usedAt: null,
  usedIp: null,
  off: false,
  revokedAt: null,
  ...more,
});

function open(team: boolean, list: KeyInfo[], make: () => Promise<NewKey> | NewKey) {
  const engine = fakeEngine({
    'remote.list': () => [server],
    'remote.keys': () => list,
    'remote.workspaces': () => [],
    'remote.keyPolicy': () => ({ maxDays: null }),
    'remote.newKey': make,
    'remote.revokeKeys': ({ ids }) => ({ revoked: ids.length }),
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <Keys server="s" team={team} />
    </>,
  );
  return engine;
}

const made: NewKey = { key: key({ name: 'ci' }), token: 's1k_made_in_a_test' };

async function askForOne() {
  await userEvent.click(await screen.findByRole('button', { name: 'New key…' }));
  const form = await screen.findByRole('dialog', { name: 'New API key' });
  await userEvent.type(within(form).getByLabelText('Key name'), 'ci');
  await userEvent.click(within(form).getByRole('button', { name: 'Create key' }));
}

afterEach(() => vi.restoreAllMocks());

describe('a key just made', () => {
  it('is still shown when the form was closed while the server made it', async () => {
    let answer = (_: NewKey) => {};
    open(
      false,
      [],
      () =>
        new Promise((done) => {
          answer = done;
        }),
    );
    await askForOne();
    await userEvent.keyboard('{Escape}');
    await act(async () => answer(made));
    const shown = await screen.findByRole('dialog', { name: 'Copy the key “ci” now' });
    expect(within(shown).getByText(made.token)).toBeVisible();
    // Nothing was copied, so closing asks first; leave it closed for the next test.
    await userEvent.click(within(shown).getByRole('button', { name: 'Done' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Close anyway' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('counts as kept only once it was really copied', async () => {
    const copy = vi.spyOn(platform, 'copy').mockRejectedValueOnce(new Error('no clipboard'));
    open(false, [], () => made);
    await askForOne();
    const shown = await screen.findByRole('dialog', { name: 'Copy the key “ci” now' });
    await userEvent.click(within(shown).getByRole('button', { name: 'Copy key' }));
    await userEvent.click(within(shown).getByRole('button', { name: 'Done' }));
    const lose = await screen.findByRole('dialog', { name: 'Close without copying?' });
    await userEvent.click(within(lose).getByRole('button', { name: 'Cancel' }));

    copy.mockResolvedValueOnce();
    await userEvent.click(within(shown).getByRole('button', { name: 'Copy key' }));
    await userEvent.click(within(shown).getByRole('button', { name: 'Done' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    // Two boxes later the keyboard is back where it all began.
    await waitFor(() => expect(screen.getByRole('button', { name: 'New key…' })).toHaveFocus());
  });
});

describe('the keys of the team', () => {
  it('say who made each and when, how long it lasts and when it was last used', async () => {
    const day = (text: string) => new Date(`${text}T12:00:00`).getTime();
    const theirs = key({
      name: 'nightly',
      account: 'linh',
      accountName: 'Linh',
      createdAt: day('2026-01-05'),
      expiresAt: day('2126-02-06'),
    });
    open(true, [theirs], () => made);
    const row = await screen.findByRole('row', { name: 'nightly' });
    expect(row).toHaveTextContent('Linh · …wxyz');
    expect(row).toHaveTextContent('Feb 6, 2126 Created Jan 5, 2026');
    expect(row).toHaveTextContent('Never');
  });

  it('offer to rotate only what the server lets this person rotate', async () => {
    const theirs = key({ id: '1', name: 'theirs', account: 'linh', accountName: 'Linh' });
    const robot = key({ id: '2', name: 'robot', account: 'svc', service: true });
    open(true, [theirs, robot, key({ id: '3', name: 'mine' })], () => made);
    const offers = async (name: string) => {
      await userEvent.click(await screen.findByRole('button', { name: `Actions for ${name}` }));
      const found = await screen.findAllByRole('menuitem');
      const words = found.map((one) => one.textContent);
      await userEvent.keyboard('{Escape}');
      await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
      return words.includes('Rotate…');
    };
    expect([await offers('theirs'), await offers('robot'), await offers('mine')]).toEqual([
      false,
      true,
      true,
    ]);
  });

  it('are revoked in packs the server takes, and counted together', async () => {
    const engine = open(true, [], () => made);
    const many = Array.from({ length: 1100 }, (_, at) => key({ id: String(at) }));
    const done = revokeChosen('s', many);
    await userEvent.click(await screen.findByRole('button', { name: 'Revoke keys' }));
    await done;
    const sizes = engine.paramsOf('remote.revokeKeys').map(({ ids }) => ids.length);
    expect(sizes).toEqual([500, 500, 100]);
  });

  it('can all be chosen at once, and stay chosen when revoking is called off', async () => {
    const engine = open(
      true,
      [key({ id: '1', name: 'one' }), key({ id: '2', name: 'two' })],
      () => made,
    );
    const all = await screen.findByRole('checkbox', { name: 'Select all' });
    await userEvent.click(screen.getByRole('checkbox', { name: 'Select one' }));
    expect(all).toHaveAttribute('aria-checked', 'mixed');
    await userEvent.click(all);
    await userEvent.click(screen.getByRole('button', { name: 'Revoke selected (2)…' }));
    const sure = await screen.findByRole('dialog', { name: 'Revoke 2 keys?' });
    await userEvent.click(within(sure).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(sure).not.toBeInTheDocument());
    expect(all).toBeChecked();
    expect(engine.paramsOf('remote.revokeKeys')).toEqual([]);
  });

  it('are found by name or owner, with a way back when none is', async () => {
    open(
      true,
      [key({ name: 'nightly' }), key({ id: '2', name: 'deploy', accountName: 'Linh' })],
      () => made,
    );
    const field = await screen.findByRole('searchbox', { name: 'Search keys' });
    await userEvent.type(field, 'linh');
    expect(screen.queryByRole('row', { name: 'nightly' })).not.toBeInTheDocument();
    expect(screen.getByRole('row', { name: 'deploy' })).toBeVisible();
    await userEvent.type(field, 'x');
    await userEvent.click(screen.getByRole('button', { name: 'Clear filters' }));
    expect(screen.getByRole('row', { name: 'nightly' })).toBeVisible();
  });
});

describe('a key that ends on a date', () => {
  const pick = async (day: string) => {
    const field = await screen.findByLabelText('Expiry date');
    fireEvent.change(field, { target: { value: day } });
  };

  it('never works past the day picked', async () => {
    const engine = open(false, [], () => made);
    await userEvent.click(await screen.findByRole('button', { name: 'New key…' }));
    const form = await screen.findByRole('dialog', { name: 'New API key' });
    await userEvent.type(within(form).getByLabelText('Key name'), 'ci');
    await userEvent.click(within(form).getByRole('combobox', { name: 'Expires' }));
    await userEvent.click(await screen.findByRole('option', { name: 'On a date…' }));
    // Starts at the life that was chosen before.
    expect(within(form).getByLabelText('Expiry date')).toHaveValue(dayOf(Date.now() + 90 * DAY));
    const create = within(form).getByRole('button', { name: 'Create key' });
    await pick(dayOf(Date.now()));
    expect(within(form).getByText('Pick a day after today.')).toBeVisible();
    expect(create).toBeDisabled();
    await pick(dayOf(Date.now() + 10 * DAY));
    await userEvent.click(create);
    await waitFor(() => expect(engine.paramsOf('remote.newKey')).toMatchObject([{ days: 10 }]));
  });
});
