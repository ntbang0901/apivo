import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { register } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { fakeEngine } from '../../../tests/engine';
import { appSettings, fillWorld } from '../../../tests/world';
import { settings } from '.';
import { SettingsTab } from './SettingsTab';

register(settings);

const open = async (page: string, change = {}) => {
  fakeEngine({ 'settings.defaults': () => appSettings(), 'settings.secrets': () => [] });
  fillWorld([], change);
  openSettings(page);
  render(<SettingsTab />);
};
const search = (text: string) =>
  userEvent.type(screen.getByRole('searchbox', { name: 'Tìm cài đặt' }), text);

describe('trang cài đặt', () => {
  beforeEach(() => openSettings('general'));

  it('tìm không dấu ra dòng ở trang khác, và chỉnh được ngay ở đó', async () => {
    await open('general');
    await search('dau nhay');
    const page = screen.getByRole('region', { name: 'Soạn thảo' });
    await userEvent.click(within(page).getByRole('switch', { name: 'Tự đóng dấu nháy' }));
    expect(useSettings.getState().editor.closeQuotes).toBe(false);
    expect(screen.queryByRole('switch', { name: 'Tự đóng ngoặc' })).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Cỡ giao diện' })).toBeNull();
  });

  it('tìm theo tên trang ra cả trang, tìm tên lệnh ra phím tắt, bấm tên trang thì tới đó', async () => {
    await open('general');
    await search('chuyển hướng');
    expect(screen.getByRole('switch', { name: /^Giữ nguyên method/ })).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Xóa ô tìm' }));
    await search('xem các phím');
    await userEvent.click(
      within(screen.getByRole('region', { name: 'Phím tắt' })).getByRole('button', {
        name: 'Phím tắt',
      }),
    );
    expect(screen.getByRole('heading', { name: 'Phím tắt' })).toBeVisible();
    expect(screen.getByRole('searchbox', { name: 'Tìm cài đặt' })).toHaveValue('');
  });

  it('chỉ mục khác mặc định mới có dấu, bấm vào thì về mặc định', async () => {
    await open('general', { zoom: 150 });
    await userEvent.click(
      await screen.findByRole('button', { name: 'Đã đổi. Đưa về mặc định: Cỡ giao diện' }),
    );
    expect(useSettings.getState().zoom).toBe(100);
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Đã đổi/ })).toBeNull());
  });

  it('cách gửi cũng có dấu khi khác mặc định', async () => {
    await open('send', { send: { ...appSettings().send, verifyTls: false, maxRedirects: 3 } });
    await userEvent.click(
      await screen.findByRole('button', { name: /mặc định: Kiểm tra chứng chỉ của server/ }),
    );
    expect(useSettings.getState().send.verifyTls).toBe(true);
    expect(useSettings.getState().send.maxRedirects).toBe(3);
  });
});
