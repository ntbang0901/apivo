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

describe('trang chủ', () => {
  it('workspace trống thì chỉ có ba việc để bắt đầu', () => {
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

  it('chưa có workspace nào khác vẫn mở được thư mục và tạo mới từ đây', async () => {
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    render(<StartPage />);
    await userEvent.click(screen.getByRole('button', { name: 'Open folder…' }));
    expect(run).toHaveBeenCalledWith('workspace.open');
    expect(screen.queryByRole('list', { name: 'Other workspaces' })).not.toBeInTheDocument();
  });

  it('workspace gắn sao đứng đầu và có dấu sao; cái có vấn đề thì nói rõ', () => {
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
      'HhongKhông đọc được s1post.yaml',
    ]);
    expect(within(rows[0] as HTMLElement).getByLabelText('Starred')).toBeInTheDocument();
  });
});
