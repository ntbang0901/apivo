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

describe('hộp xóa workspace', () => {
  it('kể đúng những gì sẽ mất hẳn', async () => {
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

  it('thư mục có thứ khác thì giữ lại, trừ khi người dùng tự đánh dấu', async () => {
    const engine = await show({ others: ['src', 'main.rs'] });
    expect(screen.getByText('Left alone: src, main.rs')).toBeInTheDocument();
    await userEvent.click(confirm());
    expect(engine.paramsOf('workspace.remove')).toEqual([{ id: 'kho', whole: false }]);
  });

  it('xóa cả thư mục thì kể tên những file đi kèm', async () => {
    await show({ companions: ['LICENSE', 'README.md'] });
    expect(screen.getByText('Includes LICENSE, README.md.')).toBeInTheDocument();
  });

  it('đánh dấu thì mới xóa cả thư mục', async () => {
    const engine = await show({ others: ['src'] });
    await userEvent.click(screen.getByRole('checkbox', { name: /src/ }));
    await userEvent.click(confirm());
    expect(engine.paramsOf('workspace.remove')).toEqual([{ id: 'kho', whole: true }]);
  });

  it('chỗ không được xóa cả thư mục thì không có ô để đánh dấu', async () => {
    await show({ others: ['Ảnh'], onlyEntries: 'đây là thư mục nhà' });
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument();
    expect(screen.getByText(/đây là thư mục nhà/)).toBeInTheDocument();
  });

  it('máy không có thùng rác thì không xóa', async () => {
    await show({ canTrash: false });
    expect(confirm()).toBeDisabled();
  });
});
