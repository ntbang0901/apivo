import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { register } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { ShortcutsPage } from './ShortcutsPage';

const command = (id: string, title: string, shortcut: string) => ({
  id,
  title: () => title,
  shortcut,
  run: () => {},
});
register({
  id: 'test',
  commands: [command('save', 'Lưu', 'Mod+S'), command('close', 'Đóng tab', 'Mod+W')],
});

const own = () => useSettings.getState().shortcuts;

async function record(name: string) {
  await userEvent.click(screen.getByRole('button', { name: `Change the shortcut for “${name}”` }));
  const box = await screen.findByRole('textbox', { name: 'Press a key combination' });
  await vi.waitFor(() => expect(box).toHaveFocus());
}

beforeEach(() => {
  fakeEngine();
  fillWorld();
  render(
    <>
      <ShortcutsPage />
      <DialogHost />
    </>,
  );
});

describe('đổi phím tắt', () => {
  it('bấm phím là ghi nhận ngay, và nhắc khi phím đó đang của lệnh khác', async () => {
    await record('Lưu');
    await userEvent.keyboard('{Control>}w{/Control}');
    expect(screen.getByText('“Đóng tab” uses this shortcut and will lose it.')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Reassign shortcut' }));
    expect(own()).toEqual({ save: 'Mod+W', close: '' });
  });

  it('tìm lệnh bằng cách bấm đúng tổ hợp phím của nó', async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Find by pressing keys' }));
    const box = await screen.findByRole('textbox', { name: 'Press a key combination' });
    await vi.waitFor(() => expect(box).toHaveFocus());
    await userEvent.keyboard('{Control>}w{/Control}');
    expect(await screen.findByText('Đóng tab')).toBeVisible();
    expect(screen.queryByText('Lưu')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: /^Looking for/ }));
    expect(screen.getByText('Lưu')).toBeVisible();
  });

  it('phím một mình thì không dùng được, trừ các phím F', async () => {
    await record('Lưu');
    await userEvent.keyboard('a');
    expect(screen.getByRole('button', { name: 'Use this shortcut' })).toBeDisabled();
    await userEvent.keyboard('{F6}');
    await userEvent.click(screen.getByRole('button', { name: 'Use this shortcut' }));
    expect(own()).toEqual({ save: 'F6' });
  });
});
