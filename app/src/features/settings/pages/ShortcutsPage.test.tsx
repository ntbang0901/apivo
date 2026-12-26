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
  await userEvent.click(screen.getByRole('button', { name: `Đổi phím tắt của “${name}”` }));
  const box = await screen.findByRole('textbox', { name: 'Bấm tổ hợp phím' });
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
    expect(screen.getByText('“Đóng tab” đang dùng phím này và sẽ mất nó.')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Lấy phím này' }));
    expect(own()).toEqual({ save: 'Mod+W', close: '' });
  });

  it('tìm lệnh bằng cách bấm đúng tổ hợp phím của nó', async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Tìm bằng cách bấm phím' }));
    const box = await screen.findByRole('textbox', { name: 'Bấm tổ hợp phím' });
    await vi.waitFor(() => expect(box).toHaveFocus());
    await userEvent.keyboard('{Control>}w{/Control}');
    expect(await screen.findByText('Đóng tab')).toBeVisible();
    expect(screen.queryByText('Lưu')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: /^Đang tìm phím/ }));
    expect(screen.getByText('Lưu')).toBeVisible();
  });

  it('phím một mình thì không dùng được, trừ các phím F', async () => {
    await record('Lưu');
    await userEvent.keyboard('a');
    expect(screen.getByRole('button', { name: 'Dùng phím này' })).toBeDisabled();
    await userEvent.keyboard('{F6}');
    await userEvent.click(screen.getByRole('button', { name: 'Dùng phím này' }));
    expect(own()).toEqual({ save: 'F6' });
  });
});
