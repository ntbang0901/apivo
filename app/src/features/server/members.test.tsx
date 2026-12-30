import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { MemberInfo } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { keepFocus } from './keepFocus';
import { Members } from './Members';

const linh: MemberInfo = {
  id: 'linh',
  login: 'linh',
  name: 'Linh',
  role: 'developer',
  active: true,
  joined: true,
  online: false,
  seen: null,
  devices: 1,
  you: false,
  canGive: ['developer', 'admin'],
  canReset: true,
  canTurnOff: true,
} as MemberInfo;

function open(more: Parameters<typeof fakeEngine>[0] = {}, people = [linh]) {
  const engine = fakeEngine({
    'remote.list': () => [],
    'remote.members': () => ({ people, canAdd: ['developer'] }),
    ...more,
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <div ref={keepFocus}>
        <Members server="s" />
      </div>
    </>,
  );
  return engine;
}

describe('the members of a server', () => {
  it('shows the new role while the server is told, and tells it once', async () => {
    let answer = () => {};
    const engine = open({
      'remote.changeMember': () =>
        new Promise((done) => {
          answer = () => done(null as never);
        }),
    });
    const role = await screen.findByRole('combobox', { name: 'Role of Linh' });
    const choose = async (name: string) => {
      await userEvent.click(role);
      await userEvent.click(await screen.findByRole('option', { name }));
    };
    await choose('Admin');
    expect(role).toHaveTextContent('Admin');
    await choose('Developer');
    expect(engine.paramsOf('remote.changeMember')).toHaveLength(1);
    // The server still says developer, and what it says is what counts.
    await act(async () => answer());
    await waitFor(() => expect(role).toHaveTextContent('Developer'));
  });

  it('offers the way out of a filter that hides everyone', async () => {
    open();
    const field = await screen.findByRole('searchbox', { name: 'Search members' });
    await userEvent.type(field, 'nobody');
    await userEvent.click(screen.getByRole('button', { name: 'Clear filters' }));
    expect(screen.getByRole('row', { name: 'Linh' })).toBeVisible();
    await userEvent.type(field, 'nobody{Escape}');
    expect(field).toHaveValue('');
  });

  it('keeps the keyboard in the list when the row it was on goes away', async () => {
    const minh = { ...linh, id: 'minh', login: 'minh', name: 'Minh', joined: false };
    const people = [{ ...linh, joined: false }, minh];
    open(
      {
        'remote.changeMember': () => {
          people.shift();
          return null as never;
        },
        'remote.members': () => ({ people: [...people], canAdd: [] }),
      },
      people,
    );
    await userEvent.click(await screen.findByRole('radio', { name: 'Invited (2)' }));
    await userEvent.click(screen.getByRole('button', { name: 'Actions for Linh' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Revoke invitation…' }));
    const sure = await screen.findByRole('dialog', { name: 'Revoke the invitation of Linh?' });
    await userEvent.click(within(sure).getByRole('button', { name: 'Revoke invitation' }));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Actions for Minh' })).toHaveFocus(),
    );
  });
});
