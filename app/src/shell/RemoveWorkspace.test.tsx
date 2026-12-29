import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RemovalPlan } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { known } from '../../tests/workspaces';
import { RemoveWorkspace } from './RemoveWorkspace';

const close = vi.fn();
const plan: RemovalPlan = {
  path: '/du-an/kho',
  entries: ['s1post.yaml', 'collections'],
  companions: [],
  others: [],
  onlyEntries: null,
  hasHistory: false,
  changes: null,
  data: { secrets: 0, drafts: 0, history: 0, trash: 0 },
  canTrash: true,
};

async function show(change: Partial<RemovalPlan>) {
  const engine = fakeEngine({ 'workspace.removal': () => ({ ...plan, ...change }) });
  render(<RemoveWorkspace known={known('kho', { name: 'Kho' })} close={close} />);
  await screen.findByText('Gone from this machine permanently');
  return engine;
}
const confirm = () => screen.getByRole('button', { name: 'Move to Trash' });

beforeEach(() => close.mockClear());

describe('the delete workspace dialog', () => {
  it('lists exactly what will be lost for good', async () => {
    const data = { secrets: 2, drafts: 1, history: 0, trash: 0 };
    const engine = await show({ data, changes: 3, hasHistory: true });
    expect(screen.getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      'Includes the Git history in this folder.',
      'Uncommitted files: 3.',
      'Secret values: 2',
      'Unsaved drafts: 1',
    ]);
    await userEvent.click(confirm());
    expect(engine.paramsOf('workspace.remove')).toEqual([{ id: 'kho', whole: true }]);
    await vi.waitFor(() => expect(close).toHaveBeenCalled());
  });

  it('a folder with other things is kept, unless the user ticks otherwise', async () => {
    const engine = await show({ others: ['src', 'main.rs'] });
    expect(screen.getByText('Left alone: src, main.rs')).toBeInTheDocument();
    await userEvent.click(confirm());
    expect(engine.paramsOf('workspace.remove')).toEqual([{ id: 'kho', whole: false }]);
  });

  it('deleting the whole folder names the files going with it', async () => {
    await show({ companions: ['LICENSE', 'README.md'] });
    expect(screen.getByText('Includes LICENSE, README.md.')).toBeInTheDocument();
  });

  it('the whole folder is only deleted when ticked', async () => {
    const engine = await show({ others: ['src'] });
    await userEvent.click(screen.getByRole('checkbox', { name: /src/ }));
    await userEvent.click(confirm());
    expect(engine.paramsOf('workspace.remove')).toEqual([{ id: 'kho', whole: true }]);
  });

  it('where deleting the whole folder is not allowed there is no checkbox', async () => {
    await show({ others: ['Ảnh'], onlyEntries: 'đây là thư mục nhà' });
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument();
    expect(screen.getByText(/đây là thư mục nhà/)).toBeInTheDocument();
  });

  it('on a machine without a trash it does not delete', async () => {
    await show({ canTrash: false });
    expect(confirm()).toBeDisabled();
  });
});
