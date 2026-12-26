import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Send } from 'lucide-react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { blankCollection, blankEnvironment, blankRequest } from '@/state/blank';
import { fillMemory } from '@/state/memory';
import * as sending from '@/state/send';
import * as settingsPage from '@/state/settingsPage';
import * as tabs from '@/state/tabs';
import { activeEnvironment } from '@/state/variables';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { fillKnown, known } from '../../tests/workspaces';
import { fillWorld } from '../../tests/world';
import { openPalette } from './CommandPalette';
import { register } from './registry';
import * as workspaceActions from './workspaceActions';

const tidy = vi.fn();
const searchAll = vi.fn();
const create = vi.fn();
register({
  id: 'test',
  commands: [{ id: 'tidy', title: () => 'Dọn dẹp', run: tidy }],
  settings: [
    {
      id: 'send',
      title: () => 'Cách gửi',
      icon: Send,
      order: 1,
      component: () => null,
      rows: () => ['Chờ tối đa'],
    },
  ],
  paletteReaders: [
    {
      id: 'address',
      order: 1,
      read: (text) =>
        text.startsWith('curl')
          ? Promise.resolve({
              title: 'Tạo từ cURL',
              icon: Send,
              action: 'Tạo',
              first: true,
              run: () => create(text),
            })
          : null,
    },
  ],
  paletteFallbacks: [
    { id: 'search', order: 1, icon: Send, title: (text) => `Tìm thêm ${text}`, run: searchAll },
  ],
});

const names = () => screen.getAllByRole('option').map((row) => row.textContent);
const type = (text: string) => userEvent.type(screen.getByRole('combobox'), text);

beforeEach(async () => {
  vi.restoreAllMocks();
  for (const mock of [tidy, searchAll, create]) mock.mockReset();
  fakeEngine();
  fillMemory({ app: {}, workspace: {} });
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') } },
    {
      id: 'send',
      parent: 'shop',
      open: true,
      doc: { kind: 'request', ...blankRequest({ name: 'Gửi thư', url: 'https://a.test/mail' }) },
    },
    { id: 'local', doc: { kind: 'environment', ...blankEnvironment('Máy tôi') } },
    { id: 'live', doc: { kind: 'environment', ...blankEnvironment('Production') } },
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

  it('mở lúc chưa bấm vào đâu thì đóng lại không nhảy sang nút nào', async () => {
    render(<button type="button">Trang chủ</button>);
    await userEvent.keyboard('{Escape}');
    await vi.waitFor(() => expect(screen.queryByRole('combobox')).toBeNull());
    // Base UI trả con trỏ ở khung hình kế tiếp.
    await new Promise((done) => setTimeout(done, 50));
    expect(document.body).toHaveFocus();
  });

  it('tìm được cả request, lệnh và trang cài đặt, gõ không dấu cũng được', async () => {
    await type('gui');
    expect(names()).toEqual([
      expect.stringContaining('Gửi thư'),
      expect.stringContaining('Cách gửi'),
      expect.stringContaining('Chờ tối đa'),
      'Tìm thêm gui',
    ]);
    await userEvent.keyboard('{Escape}');
  });

  it('chọn một dòng cài đặt thì mở đúng trang và đúng dòng đó', async () => {
    const open = vi.spyOn(settingsPage, 'openSettings').mockReturnValue();
    await type('cho toi da{Enter}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send', 'Chờ tối đa'));
    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
  });

  it('dấu > chỉ tìm lệnh và cài đặt', async () => {
    await type('>');
    expect(names()).toEqual([
      expect.stringContaining('Dọn dẹp'),
      expect.stringContaining('Cách gửi'),
      expect.stringContaining('Chờ tối đa'),
    ]);
    await type('don{Enter}');
    await vi.waitFor(() => expect(tidy).toHaveBeenCalledOnce());
  });

  it('dấu @ đổi môi trường chứ không mở ra sửa', async () => {
    const open = vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('@prod{Enter}');
    await vi.waitFor(() => expect(activeEnvironment()).toBe('live'));
    expect(open).not.toHaveBeenCalled();
  });

  it('Alt+Enter mở ở khung bên cạnh, phím mũi tên đi vòng', async () => {
    const open = vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('thu{ArrowDown}{ArrowUp}{Alt>}{Enter}{/Alt}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send', { beside: true }));
  });

  it('⌘Enter mở request rồi gửi luôn', async () => {
    vi.spyOn(tabs, 'openItem').mockReturnValue();
    const send = vi.spyOn(sending, 'sendRequest').mockResolvedValue(null);
    await type('thu{Meta>}{Enter}{/Meta}');
    await vi.waitFor(() => expect(send).toHaveBeenCalledWith('send'));
  });

  it('không có gì khớp thì mời tìm trong cả workspace', async () => {
    await type('zzz');
    expect(names()).toEqual(['Tìm thêm zzz']);
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(searchAll).toHaveBeenCalledWith('zzz'));
  });

  it('lệnh nhiều dòng dán vào được đọc nguyên bản', async () => {
    const text = "curl https://a.test \\\n  -d 'một\nhai'";
    await userEvent.paste(text);
    expect(screen.getByRole('combobox')).toHaveValue("curl https://a.test -d 'một hai'");
    await vi.waitFor(() => expect(names()[0]).toBe('Tạo từ cURL'));
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(create).toHaveBeenCalledWith(text));
  });

  it('thứ vừa dùng đứng ở nhóm Gần đây', async () => {
    vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('may toi{Enter}');
    await vi.waitFor(() => expect(screen.queryByRole('combobox')).not.toBeInTheDocument());
    await vi.waitFor(() => expect(tabs.openItem).toHaveBeenCalled());
    act(() => void openPalette());
    expect(await screen.findByText('Gần đây')).toBeVisible();
    expect(names()[0]).toContain('Máy tôi');
  });

  it('sang được workspace khác, không kể cái đang mở và cái đã lưu trữ', async () => {
    const visit = vi.spyOn(workspaceActions, 'visit').mockResolvedValue(true);
    await userEvent.keyboard('{Escape}');
    const lost = known('kho-sách', { presence: 'missing' });
    fillKnown([known('kho-này'), known('kho-cũ', { archivedAt: 1 }), lost]);
    act(() => void openPalette());
    await screen.findByRole('combobox');
    await type('kho');
    expect(names()).toEqual(['Kkho-sáchKhông thấy thư mục · /du-an/kho-sách', 'Tìm thêm kho']);
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(visit).toHaveBeenCalledWith(lost));
  });

  it('request chưa đặt tên vẫn có chữ để nhận ra', async () => {
    await userEvent.keyboard('{Escape}');
    const blank = {
      kind: 'request' as const,
      ...blankRequest({ name: '', url: 'https://a.test/trong' }),
    };
    fillWorld([
      { id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') } },
      { id: 'blank', parent: 'shop', doc: blank },
    ]);
    act(() => void openPalette());
    await screen.findByRole('combobox');
    await type('trong');
    expect(names()[0]).toContain('Chưa đặt tên');
  });
});
