import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { ask, DialogHost } from '@/ui/dialogs';
import { ToastHost, toast } from '@/ui/toast';
import { fakeEngine } from '../../tests/engine';
import { register } from './registry';
import {
  assignedTo,
  commandFor,
  listenForShortcuts,
  ownerOf,
  pressedKeys,
  setShortcut,
  shortcutOf,
} from './shortcuts';

const command = (id: string, shortcut?: string) => ({
  id,
  title: () => id,
  ...(shortcut ? { shortcut } : {}),
  run: () => {},
});
const save = command('save', 'Mod+S');
const find = command('find', 'Mod+F');
const plain = command('plain');
const send = { ...command('send', 'Mod+Enter'), run: vi.fn() };
const open = { ...command('open', 'Mod+O'), anywhere: true, run: vi.fn() };
const start = { ...command('start', 'Mod+R'), once: true, run: vi.fn() };
register({ id: 'test', commands: [save, find, plain, send, open, start] });

/** jsdom không phải máy Mac, nên phím chính là Ctrl. */
const press = (key: string) =>
  document.body.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey: true, bubbles: true }));

describe('phím tắt', () => {
  beforeEach(() => {
    fakeEngine();
    useSettings.setState({ shortcuts: {} });
    useSession.setState({ phase: 'open' });
    send.run.mockClear();
    open.run.mockClear();
  });
  const own = () => useSettings.getState().shortcuts;

  it('phím gốc nhường cho lệnh mà người dùng đã gán phím đó', () => {
    useSettings.setState({ shortcuts: { plain: 'Mod+S' } });
    expect(assignedTo(plain)).toBe('Mod+S');
    expect(assignedTo(save)).toBeUndefined();
    expect(commandFor('Mod+S')?.id).toBe('plain');
  });

  it('đọc được tổ hợp phím dù Option và Shift làm đổi ký tự', () => {
    const press = (some: Partial<KeyboardEvent>) =>
      pressedKeys(
        {
          key: '',
          code: '',
          metaKey: false,
          ctrlKey: false,
          altKey: false,
          shiftKey: false,
          ...some,
        },
        true,
      );
    expect(press({ key: 's', code: 'KeyS', metaKey: true })).toBe('Mod+S');
    expect(press({ key: 'ç', code: 'KeyC', metaKey: true, altKey: true })).toBe('Mod+Alt+C');
    expect(press({ key: '{', code: 'BracketLeft', metaKey: true, shiftKey: true })).toBe(
      'Mod+Shift+[',
    );
    expect(press({ key: 'Shift', code: 'ShiftLeft', shiftKey: true })).toBeNull();
  });

  it('đổi phím thì phím cũ thôi tác dụng', () => {
    setShortcut('save', 'Mod+Alt+S');
    expect(shortcutOf(save)).toBe('Mod+Alt+S');
    expect(commandFor('Mod+S')).toBeUndefined();
    expect(commandFor('Mod+Alt+S')?.id).toBe('save');
  });

  it('lấy phím của lệnh khác thì lệnh đó mất phím', () => {
    expect(ownerOf('Mod+F', 'save')?.id).toBe('find');
    setShortcut('save', 'Mod+F');
    expect(commandFor('Mod+F')?.id).toBe('save');
    expect(shortcutOf(find)).toBe('');
  });

  it('đặt về phím gốc thì không còn gì phải nhớ', () => {
    setShortcut('save', 'Mod+Alt+S');
    setShortcut('save', null);
    expect(own()).toEqual({});
  });

  it('Backspace ngoài ô nhập không đưa app về trang trước', () => {
    const stop = listenForShortcuts();
    const input = document.body.appendChild(document.createElement('input'));
    const isBlocked = (target: Element) =>
      !target.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Backspace', bubbles: true, cancelable: true }),
      );
    expect(isBlocked(document.body)).toBe(true);
    expect(isBlocked(input)).toBe(false);
    input.remove();
    stop();
  });

  it('giữ phím thì lệnh chỉ nên chạy một lần không chạy thêm', () => {
    const stop = listenForShortcuts();
    const hold = { key: 'r', ctrlKey: true, bubbles: true, repeat: true };
    press('r');
    document.body.dispatchEvent(new KeyboardEvent('keydown', hold));
    expect(start.run).toHaveBeenCalledOnce();
    stop();
  });

  it('thông báo ở góc màn hình không chặn phím tắt, còn hộp thoại thì chặn', async () => {
    const stop = listenForShortcuts();
    render(
      <>
        <DialogHost />
        <ToastHost />
      </>,
    );
    act(() => toast('Đã xóa', { kind: 'error' }));
    await screen.findAllByText('Đã xóa');
    press('Enter');
    expect(send.run).toHaveBeenCalledOnce();

    act(() => void ask({ title: 'Đổi tên', label: 'Tên' }));
    await screen.findByRole('dialog', { name: 'Đổi tên' });
    press('Enter');
    expect(send.run).toHaveBeenCalledOnce();
    act(() => screen.getByRole('button', { name: 'Cancel' }).click());
    stop();
  });

  it('khung giữ phím nào thì lệnh cùng phím đó không chạy khi con trỏ ở trong khung', () => {
    const stop = listenForShortcuts();
    const box = document.body.appendChild(document.createElement('div'));
    box.dataset.ownKeys = 'Mod+K Mod+Enter';
    const inside = box.appendChild(document.createElement('textarea'));
    const pressIn = (key: string) => {
      const event = new KeyboardEvent('keydown', {
        key,
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      inside.dispatchEvent(event);
      return event.defaultPrevented;
    };
    expect(pressIn('Enter')).toBe(false);
    expect(send.run).not.toHaveBeenCalled();
    // Khung nằm trong giữ phím riêng của nó, không làm mất phím của khung bọc ngoài.
    inside.dataset.ownKeys = 'Mod+/';
    expect(pressIn('Enter')).toBe(false);
    expect(send.run).not.toHaveBeenCalled();
    expect(pressIn('o')).toBe(true);
    expect(open.run).toHaveBeenCalledOnce();
    press('Enter');
    expect(send.run).toHaveBeenCalledOnce();
    box.remove();
    stop();
  });

  it('chưa mở workspace nào thì chỉ những lệnh không cần workspace mới chạy', () => {
    const stop = listenForShortcuts();
    useSession.setState({ phase: 'welcome' });
    press('Enter');
    press('o');
    expect(send.run).not.toHaveBeenCalled();
    expect(open.run).toHaveBeenCalledOnce();
    stop();
  });

  it('tắt hết phím tắt thì không phím nào chạy lệnh, nhưng vẫn nhớ phím đã gán', () => {
    const stop = listenForShortcuts();
    useSettings.setState({ shortcutsOn: false });
    press('Enter');
    expect(send.run).not.toHaveBeenCalled();
    expect(shortcutOf(send)).toBeUndefined();
    expect(assignedTo(send)).toBe('Mod+Enter');
    useSettings.setState({ shortcutsOn: true });
    press('Enter');
    expect(send.run).toHaveBeenCalledOnce();
    stop();
  });

  it('tắt phím tắt, và đặt phím cho lệnh vốn không có', () => {
    setShortcut('save', '');
    expect(commandFor('Mod+S')).toBeUndefined();
    setShortcut('plain', 'F6');
    expect(commandFor('F6')?.id).toBe('plain');
    setShortcut('plain', '');
    expect(own()).toEqual({ save: '' });
  });
});
