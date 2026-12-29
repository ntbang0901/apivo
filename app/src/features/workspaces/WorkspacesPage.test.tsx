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
  it('recently used first, clicking a column head changes the sort', async () => {
    expect(names()).toEqual(['Star Đang mở', 'Star Có Git', 'Star Mất']);
    await userEvent.click(screen.getByRole('button', { name: 'Size' }));
    expect(names()[0]).toBe('Star Có Git');
    expect(screen.getByRole('columnheader', { name: 'Size' })).toHaveAttribute(
      'aria-sort',
      'descending',
    );
  });

  it('says which have uncommitted files and which lost their folder', () => {
    expect(screen.getByText('Uncommitted files: 4')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Locate…' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Mất' })).not.toBeInTheDocument();
  });

  it('archived ones are separate, and a search finding nothing can be cleared at once', async () => {
    await userEvent.click(screen.getByRole('tab', { name: /Archived/ }));
    expect(names()).toEqual(['Star Cũ']);
    await userEvent.type(screen.getByRole('searchbox'), 'zzz');
    await userEvent.click(screen.getByText('Clear search'));
    expect(names()).toEqual(['Star Cũ']);
  });

  it('star right in the table', async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Star Có Git' }));
    expect(engine.paramsOf('workspace.star')).toEqual([{ id: 'Có Git', starred: true }]);
  });
});
