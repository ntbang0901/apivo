import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { ServiceAccount } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Services } from './Services';

const orders: ServiceAccount = {
  id: 'svc',
  name: 'Orders CI',
  role: 'editor',
  workspace: 'w',
  workspaceName: 'Orders',
  root: null,
  rootName: null,
  active: true,
  createdAt: 0,
  keys: 0,
  usedAt: null,
};
const workspaces = [
  { id: 'w', name: 'Orders', items: 0, canEdit: true, canShare: true, here: false },
];

function open(list: ServiceAccount[]) {
  const engine = fakeEngine({
    'remote.services': () => list,
    'remote.workspaces': () => workspaces,
    'remote.collections': () => [
      { id: 'c', name: 'Checkout API' },
      { id: 'n', name: '' },
    ],
    'remote.addService': () => orders,
    'remote.changeService': () => ({ ...orders, active: false }),
    'remote.removeService': () => null,
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <Services server="s" />
    </>,
  );
  return engine;
}

const asked = (engine: ReturnType<typeof fakeEngine>, method: string) =>
  engine.calls.filter((one) => one.method === method).map((one) => one.params);

describe('service accounts', () => {
  it('are made with a role on one workspace', async () => {
    const engine = open([]);
    expect(await screen.findByText('No service accounts yet.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'New service account…' }));
    const form = await screen.findByRole('dialog', { name: 'New service account' });
    const create = within(form).getByRole('button', { name: 'Create account' });
    expect(create).toBeDisabled();
    await userEvent.type(within(form).getByLabelText('Account name'), 'Orders CI');
    await userEvent.click(within(form).getByRole('combobox', { name: 'Role' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Editor' }));
    await userEvent.click(create);
    await waitFor(() => expect(form).not.toBeInTheDocument());
    expect(asked(engine, 'remote.addService')).toEqual([
      { server: 's', name: 'Orders CI', role: 'editor', workspace: 'w' },
    ]);
  });

  it('can be kept to one collection, unless the role is admin', async () => {
    const engine = open([{ ...orders, root: 'c', rootName: 'Checkout API' }]);
    const row = await screen.findByRole('row', { name: 'Orders CI' });
    expect(row).toHaveTextContent('Editor · Orders · Checkout API');
    await userEvent.click(screen.getByRole('button', { name: 'New service account…' }));
    const form = await screen.findByRole('dialog', { name: 'New service account' });
    await userEvent.type(within(form).getByLabelText('Account name'), 'Checkout CI');
    const role = within(form).getByRole('combobox', { name: 'Role' });
    await userEvent.click(role);
    await userEvent.click(await screen.findByRole('option', { name: 'Viewer' }));
    const collection = within(form).getByRole('combobox', { name: 'Collection' });
    await waitFor(() => expect(collection).not.toHaveAttribute('data-disabled'));
    await userEvent.click(collection);
    expect(await screen.findByRole('option', { name: 'Untitled' })).toBeVisible();
    await userEvent.click(await screen.findByRole('option', { name: 'Checkout API' }));
    await userEvent.click(role);
    await userEvent.click(await screen.findByRole('option', { name: 'Admin' }));
    expect(within(form).queryByRole('combobox', { name: 'Collection' })).not.toBeInTheDocument();
    await userEvent.click(role);
    await userEvent.click(await screen.findByRole('option', { name: 'Viewer' }));
    await userEvent.click(within(form).getByRole('button', { name: 'Create account' }));
    await waitFor(() => expect(form).not.toBeInTheDocument());
    expect(asked(engine, 'remote.addService')).toEqual([
      { server: 's', name: 'Checkout CI', role: 'viewer', workspace: 'w', root: 'c' },
    ]);
  });

  it('are turned off at once and deleted only after agreeing', async () => {
    const engine = open([orders]);
    const row = await screen.findByRole('row', { name: 'Orders CI' });
    expect(row).toHaveTextContent('Editor · Orders');
    const actions = within(row).getByRole('button', { name: 'Actions for Orders CI' });
    await userEvent.click(actions);
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Turn off' }));
    await waitFor(() =>
      expect(asked(engine, 'remote.changeService')).toEqual([
        { server: 's', service: 'svc', active: false },
      ]),
    );
    await userEvent.click(actions);
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete…' }));
    const sure = await screen.findByRole('dialog', {
      name: 'Delete the service account “Orders CI”?',
    });
    expect(asked(engine, 'remote.removeService')).toEqual([]);
    await userEvent.click(within(sure).getByRole('button', { name: 'Delete account' }));
    await waitFor(() =>
      expect(asked(engine, 'remote.removeService')).toEqual([{ server: 's', service: 'svc' }]),
    );
  });
});
