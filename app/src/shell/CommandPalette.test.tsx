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

describe('the command palette', () => {
  it('takes typing as soon as it appears, and closing returns focus', async () => {
    await userEvent.keyboard('{Escape}');
    render(<button type="button">Cây</button>);
    const tree = screen.getByRole('button', { name: 'Cây' });
    tree.focus();
    act(() => void openPalette());
    // No waiting: text typed while waiting would fall into the tree.
    expect(screen.getByRole('combobox')).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    await vi.waitFor(() => expect(tree).toHaveFocus());
  });

  it('opened with nothing focused, closing jumps to no button', async () => {
    render(<button type="button">Trang chủ</button>);
    await userEvent.keyboard('{Escape}');
    await vi.waitFor(() => expect(screen.queryByRole('combobox')).toBeNull());
    // Base UI returns focus on the next frame.
    await new Promise((done) => setTimeout(done, 50));
    expect(document.body).toHaveFocus();
  });

  it('finds requests, commands and settings pages, without typing accents', async () => {
    await type('gui');
    expect(names()).toEqual([
      expect.stringContaining('Gửi thư'),
      expect.stringContaining('Cách gửi'),
      expect.stringContaining('Chờ tối đa'),
      'Tìm thêm gui',
    ]);
    await userEvent.keyboard('{Escape}');
  });

  it('choosing a setting row opens the right page and row', async () => {
    const open = vi.spyOn(settingsPage, 'openSettings').mockReturnValue();
    await type('cho toi da{Enter}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send', 'Chờ tối đa'));
    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
  });

  it('a > prefix searches only commands and settings', async () => {
    await type('>');
    expect(names()).toEqual([
      expect.stringContaining('Dọn dẹp'),
      expect.stringContaining('Cách gửi'),
      expect.stringContaining('Chờ tối đa'),
    ]);
    await type('don{Enter}');
    await vi.waitFor(() => expect(tidy).toHaveBeenCalledOnce());
  });

  it('an @ prefix switches environment instead of opening it for editing', async () => {
    const open = vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('@prod{Enter}');
    await vi.waitFor(() => expect(activeEnvironment()).toBe('live'));
    expect(open).not.toHaveBeenCalled();
  });

  it('Alt+Enter opens in the side group, arrows wrap around', async () => {
    const open = vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('thu{ArrowDown}{ArrowUp}{Alt>}{Enter}{/Alt}');
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith('send', { beside: true }));
  });

  it('⌘Enter opens a request and sends it', async () => {
    vi.spyOn(tabs, 'openItem').mockReturnValue();
    const send = vi.spyOn(sending, 'sendRequest').mockResolvedValue(null);
    await type('thu{Meta>}{Enter}{/Meta}');
    await vi.waitFor(() => expect(send).toHaveBeenCalledWith('send'));
  });

  it('with no match it offers to search the whole workspace', async () => {
    await type('zzz');
    expect(names()).toEqual(['Tìm thêm zzz']);
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(searchAll).toHaveBeenCalledWith('zzz'));
  });

  it('a pasted multiline command is read verbatim', async () => {
    const text = "curl https://a.test \\\n  -d 'một\nhai'";
    await userEvent.paste(text);
    expect(screen.getByRole('combobox')).toHaveValue("curl https://a.test -d 'một hai'");
    await vi.waitFor(() => expect(names()[0]).toBe('Tạo từ cURL'));
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(create).toHaveBeenCalledWith(text));
  });

  it('what was just used is in the Recent group', async () => {
    vi.spyOn(tabs, 'openItem').mockReturnValue();
    await type('may toi{Enter}');
    await vi.waitFor(() => expect(screen.queryByRole('combobox')).not.toBeInTheDocument());
    await vi.waitFor(() => expect(tabs.openItem).toHaveBeenCalled());
    act(() => void openPalette());
    expect(await screen.findByText('Recent')).toBeVisible();
    expect(names()[0]).toContain('Máy tôi');
  });

  it('switches to other workspaces, excluding the open and archived ones', async () => {
    const visit = vi.spyOn(workspaceActions, 'visit').mockResolvedValue(true);
    await userEvent.keyboard('{Escape}');
    const lost = known('kho-sách', { presence: 'missing' });
    fillKnown([known('kho-này'), known('kho-cũ', { archivedAt: 1 }), lost]);
    act(() => void openPalette());
    await screen.findByRole('combobox');
    await type('kho');
    expect(names()).toEqual(['Kkho-sáchFolder is missing · /du-an/kho-sách', 'Tìm thêm kho']);
    await userEvent.keyboard('{Enter}');
    await vi.waitFor(() => expect(visit).toHaveBeenCalledWith(lost));
  });

  it('an unnamed request still has text to recognize it', async () => {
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
    expect(names()[0]).toContain('Untitled');
  });
});
