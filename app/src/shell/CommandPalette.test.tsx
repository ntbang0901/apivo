import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Send } from 'lucide-react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import * as settingsPage from '@/state/settingsPage';
import * as tabs from '@/state/tabs';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { openPalette } from './CommandPalette';
import { register } from './registry';

const tidy = vi.fn();
register({
  id: 'test',
  commands: [{ id: 'tidy', title: () => 'Dọn dẹp', run: tidy }],
  settings: [{ id: 'send', title: () => 'Cách gửi', icon: Send, order: 1, component: () => null }],
});

const names = () => screen.getAllByRole('option').map((row) => row.textContent);

beforeEach(async () => {
  fakeEngine();
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') } },
    {
      id: 'send',
      parent: 'shop',
      doc: { kind: 'request', ...blankRequest({ name: 'Gửi thư', url: 'https://a.test/mail' }) },
    },
  ]);
  render(<DialogHost />);
  void openPalette();
  await vi.waitFor(() => expect(screen.getByRole('combobox')).toHaveFocus());
});

describe('bảng tìm nhanh', () => {
  it('nhận chữ ngay lúc hiện ra, đóng lại thì con trỏ về chỗ cũ', async () => {
    await userEvent.keyboard('{Escape}');
    render(<button type="button">Cây</button>);
    const tree = screen.getByRole('button', { name: 'Cây' });
    tree.focus();
    act(() => void openPalette());
    // Không đợi: chữ gõ trong lúc đợi sẽ rơi vào cây.
    expect(screen.getByRole('combobox')).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    await vi.waitFor(() => expect(tree).toHaveFocus());
  });

  it('tìm được cả request, lệnh và trang cài đặt, gõ không dấu cũng được', async () => {
    await userEvent.keyboard('gui');
    expect(names()).toEqual([
      expect.stringContaining('Gửi thư'),
      expect.stringContaining('Cách gửi'),
    ]);
    await userEvent.keyboard('{Escape}');
  });

  it('chọn trang cài đặt thì mở đúng trang đó', async () => {
    const open = vi.spyOn(settingsPage, 'openSettings').mockReturnValue();
    await userEvent.keyboard('cach gui');
    expect(names()).toEqual([expect.stringContaining('Cách gửi')]);
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send'));
    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
  });

  it('dấu > chỉ tìm lệnh và cài đặt', async () => {
    await userEvent.keyboard('>');
    expect(names()).toEqual([
      expect.stringContaining('Dọn dẹp'),
      expect.stringContaining('Cách gửi'),
    ]);
    await userEvent.keyboard('don{Enter}');
    await vi.waitFor(() => expect(tidy).toHaveBeenCalledOnce());
  });

  it('phím mũi tên đi vòng, ⌘Enter mở ở khung bên cạnh', async () => {
    const open = vi.spyOn(tabs, 'openItem').mockReturnValue();
    await userEvent.keyboard('thu{ArrowDown}{ArrowUp}{Meta>}{Enter}{/Meta}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send', { beside: true }));
  });
});
