import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { House } from 'lucide-react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { blankCollection } from '@/state/blank';
import { fakeEngine } from '../../tests/engine';
import { fillKnown, known } from '../../tests/workspaces';
import { fillWorld } from '../../tests/world';
import { shell } from './feature';
import * as registry from './registry';
import { StartPage } from './StartPage';

registry.register(shell);
const shop = { kind: 'collection' as const, ...blankCollection('Cửa hàng') };

beforeEach(() => {
  fakeEngine();
  fillKnown([known('dang-mo')]);
  fillWorld([{ id: 'shop', doc: shop }]);
});

describe('the home page', () => {
  it('an empty workspace has just three things to start', () => {
    fillWorld();
    render(<StartPage />);
    const steps = screen.getByRole('region', { name: 'Start' });
    expect(within(steps).getAllByRole('button')).toHaveLength(3);
    expect(screen.queryByText('Handy shortcuts')).not.toBeInTheDocument();
  });

  it('an empty workspace also offers every item kind besides requests, taken from the kind list', async () => {
    fillWorld();
    const made: string[] = [];
    const creator = (id: string, title: string) => ({
      id,
      title: () => title,
      icon: House,
      order: 20,
      run: () => made.push(id),
    });
    registry.register({
      id: 'sockets-fake',
      vietnamese: {},
      creators: [creator('websocket', 'WebSocket'), creator('dataset', 'Dataset')],
      itemKinds: [{ kind: 'websocket' } as registry.ItemKind],
    });
    render(<StartPage />);
    const others = screen.getByRole('group', { name: 'Or start with' });
    expect(within(others).getAllByRole('button')).toHaveLength(1);
    await userEvent.click(within(others).getByRole('button', { name: 'WebSocket' }));
    expect(made).toEqual(['websocket']);
  });

  it('with no other workspace you can still open a folder or create one from here', async () => {
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    render(<StartPage />);
    await userEvent.click(screen.getByRole('button', { name: 'Open folder…' }));
    expect(run).toHaveBeenCalledWith('workspace.open');
    expect(screen.queryByRole('list', { name: 'Other workspaces' })).not.toBeInTheDocument();
  });

  it('starred workspaces come first with a star; ones with problems say so', () => {
    fillKnown([
      known('dang-mo'),
      known('kho'),
      known('hong', { presence: 'broken', problem: 'dòng 3' }),
      known('cong-ty', { starred: true }),
    ]);
    render(<StartPage />);
    const list = screen.getByRole('list', { name: 'Other workspaces' });
    const rows = within(list).getAllByRole('button');
    expect(rows.map((row) => row.textContent)).toEqual([
      'Ccong-tycong-ty',
      'Kkhokho',
      "HhongCan't read the workspace file",
    ]);
    expect(within(rows[0] as HTMLElement).getByLabelText('Starred')).toBeInTheDocument();
  });
});
