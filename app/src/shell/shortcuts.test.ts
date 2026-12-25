import { beforeEach, describe, expect, it } from 'vitest';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../tests/engine';
import { register } from './registry';
import {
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
register({ id: 'test', commands: [save, find, plain] });

describe('phím tắt', () => {
  beforeEach(() => {
    fakeEngine();
    useSettings.setState({ shortcuts: {} });
  });
  const own = () => useSettings.getState().shortcuts;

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

  it('tắt phím tắt, và đặt phím cho lệnh vốn không có', () => {
    setShortcut('save', '');
    expect(commandFor('Mod+S')).toBeUndefined();
    setShortcut('plain', 'F6');
    expect(commandFor('F6')?.id).toBe('plain');
    setShortcut('plain', '');
    expect(own()).toEqual({ save: '' });
  });
});
