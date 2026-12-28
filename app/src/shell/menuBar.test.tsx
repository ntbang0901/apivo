import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, type MenuBarMenu, platform } from '@/platform';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { ask, DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { keepMenuBar } from './menuBar';
import { register } from './registry';

let ready = false;
const send = vi.fn();
register({
  id: 'test',
  commands: [
    { id: 'two', title: () => 'Lưu', shortcut: 'Mod+S', menu: ['file', 210], run: () => {} },
    { id: 'one', title: () => 'Tạo mới', menu: ['file', 110], run: () => {} },
    { id: 'hide', title: () => 'Không có trong menu', run: () => {} },
    {
      id: 'send',
      title: () => 'Gửi',
      shortcut: 'Mod+Enter',
      menu: ['request', 100],
      enabled: () => ready,
      run: send,
    },
  ],
});

const original = { ...platform };
let drawn: MenuBarMenu[][];
let stop: () => void;

const entriesOf = (title: string) => drawn.at(-1)?.find((menu) => menu.title === title)?.entries;
const labels = (title: string) =>
  entriesOf(title)?.map((entry) => (entry === '-' ? '-' : entry.label));
const find = (title: string, label: string) => {
  const entry = entriesOf(title)?.find((one) => one !== '-' && one.label === label);
  if (!entry || entry === '-' || !('run' in entry)) throw new Error(`không có mục ${label}`);
  return entry;
};

beforeEach(() => {
  fakeEngine();
  fillWorld();
  useSession.setState({ phase: 'open' });
  ready = false;
  drawn = [];
  adoptPlatform({ ...original, setMenuBar: (menus) => drawn.push(menus) });
  vi.useFakeTimers();
  stop = keepMenuBar();
});
afterEach(() => {
  stop();
  vi.useRealTimers();
  adoptPlatform(original);
});

test('lệnh vào đúng menu, theo thứ tự, mỗi nhóm trăm cách nhau một đường kẻ', () => {
  expect(labels('File')).toEqual(['Tạo mới', '-', 'Lưu']);
  expect(find('File', 'Lưu').shortcut).toBe('Mod+S');
  expect(labels('Edit')).toContain('Copy');
});

test('đổi phím tắt hay đổi trạng thái thì vẽ lại, không đổi gì thì thôi', () => {
  expect(find('Request', 'Gửi').enabled).toBe(false);
  useSettings.setState({ zoom: 110 });
  vi.runAllTimers();
  expect(drawn).toHaveLength(1);

  ready = true;
  useSettings.setState({ shortcuts: { send: 'Mod+Alt+Enter' } });
  vi.runAllTimers();
  expect(drawn).toHaveLength(2);
  expect(find('Request', 'Gửi')).toMatchObject({ enabled: true, shortcut: 'Mod+Alt+Enter' });
});

test('chưa mở workspace thì mục cần workspace bị mờ', () => {
  expect(find('File', 'Lưu').enabled).toBe(true);
  useSession.setState({ phase: 'welcome' });
  vi.runAllTimers();
  expect(find('File', 'Lưu').enabled).toBe(false);
});

test('hộp thoại đang mở thì mục trong menu không làm gì', async () => {
  ready = true;
  render(<DialogHost />);
  find('Request', 'Gửi').run();
  expect(send).toHaveBeenCalledOnce();
  vi.useRealTimers();
  act(() => void ask({ title: 'Đổi tên', label: 'Tên' }));
  await screen.findByRole('dialog');
  find('Request', 'Gửi').run();
  expect(send).toHaveBeenCalledOnce();
  act(() => screen.getByRole('button', { name: 'Cancel' }).click());
});
