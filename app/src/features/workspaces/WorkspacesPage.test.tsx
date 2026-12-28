import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { fillMemory } from '@/state/memory';
import { useDetails } from '@/state/workspaces';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { WorkspacesPage } from './WorkspacesPage';

let engine: FakeEngine;
const numbers = { collections: 1, environments: 0, requests: 1 };
const names = () =>
  screen
    .getAllByRole('row')
    .slice(1)
    .map((row) => within(row).getAllByRole('button')[0]?.getAttribute('aria-label'));

beforeEach(() => {
  engine = fakeEngine();
  fillMemory({ app: {}, workspace: {} });
  fillKnown([
    known('Đang mở', { openedAt: 3 }),
    known('Có Git', { openedAt: 2, branch: 'main' }),
    known('Mất', { openedAt: 1, presence: 'missing' }),
    known('Cũ', { archivedAt: 1 }),
  ]);
  useDetails.setState({
    'Đang mở': { ...numbers, changes: null, size: 10 },
    'Có Git': { ...numbers, changes: 4, size: 2048 },
  });
  render(<WorkspacesPage />);
});

describe('trang Workspace', () => {
  it('mới dùng đứng trước, bấm đầu cột thì đổi cách xếp', async () => {
    expect(names()).toEqual(['Star Unlocked', 'Star In Git', 'Star Mất']);
    await userEvent.click(screen.getByRole('button', { name: 'Size' }));
    expect(names()[0]).toBe('Star In Git');
    expect(screen.getByRole('columnheader', { name: 'Size' })).toHaveAttribute(
      'aria-sort',
      'descending',
    );
  });

  it('nói rõ cái nào còn file chưa commit và cái nào mất thư mục', () => {
    expect(screen.getByText('Uncommitted files: 4')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Locate…' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Mất' })).not.toBeInTheDocument();
  });

  it('cái đã lưu trữ nằm riêng, tìm không thấy thì xóa ô tìm được ngay', async () => {
    await userEvent.click(screen.getByRole('tab', { name: /Archived/ }));
    expect(names()).toEqual(['Star Cũ']);
    await userEvent.type(screen.getByRole('searchbox'), 'zzz');
    await userEvent.click(screen.getByText('Clear search'));
    expect(names()).toEqual(['Star Cũ']);
  });

  it('gắn sao ngay trong bảng', async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Star In Git' }));
    expect(engine.paramsOf('workspace.star')).toEqual([{ id: 'Có Git', starred: true }]);
  });
});
