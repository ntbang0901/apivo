import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type AppNews, adoptPlatform, platform } from '@/platform';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { appSettings } from '../../../tests/world';
import { openUpdate } from './open';
import { checkForUpdate, useUpdates } from './state';
import { UpdateStatus } from './UpdateStatus';
import { watchForUpdates } from './watch';

const original = { ...platform };
const news: AppNews = { version: '0.3.0', notes: '- Faster search', ready: false };
const updates = { check: vi.fn(), install: vi.fn(), restart: vi.fn() };

beforeEach(() => {
  vi.resetAllMocks();
  updates.check.mockResolvedValue(news);
  updates.install.mockResolvedValue(undefined);
  adoptPlatform({ ...original, updates });
  useSettings.setState(appSettings());
  useUpdates.setState({ stage: 'idle', news: null, percent: 0, problem: null });
});

afterEach(() => {
  vi.useRealTimers();
  adoptPlatform(original);
});

function show() {
  render(
    <>
      <UpdateStatus />
      <DialogHost />
      <ToastHost />
    </>,
  );
}

const press = (name: string) => userEvent.click(screen.getByRole('button', { name }));

describe('cập nhật app', () => {
  it('chưa có bản mới thì thanh dưới không thêm gì', () => {
    show();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('có bản mới thì xem được có gì mới, tải với phần trăm rồi mở lại', async () => {
    let finish = () => {};
    updates.install.mockImplementation((onProgress: (percent: number) => void) => {
      onProgress(42);
      return new Promise<void>((done) => {
        finish = done;
      });
    });
    show();
    await act(checkForUpdate);
    await press('Cập nhật lên 0.3.0');
    expect(await screen.findByText('Faster search')).toBeInTheDocument();
    expect(updates.install).not.toHaveBeenCalled();
    await press('Tải và cài');
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    await act(async () => finish());
    await press('Mở lại ngay');
    expect(updates.restart).toHaveBeenCalledOnce();
    await press('Để sau');
    expect(screen.getByRole('button', { name: 'Mở lại để cập nhật' })).toBeInTheDocument();
  });

  it('tải hỏng thì nói lý do và cho thử lại', async () => {
    updates.install.mockRejectedValueOnce({ kind: 'untrusted', detail: 'bad signature' });
    show();
    await act(checkForUpdate);
    await press('Cập nhật lên 0.3.0');
    await press('Tải và cài');
    expect(await screen.findByRole('alert')).toHaveTextContent('không đúng chữ ký');
    await press('Thử lại');
    expect(await screen.findByRole('button', { name: 'Mở lại ngay' })).toBeInTheDocument();
  });

  it('mất mạng lúc hỏi thì hộp thoại nói ra', async () => {
    updates.check.mockRejectedValue({ kind: 'offline', detail: '' });
    show();
    act(openUpdate);
    await act(checkForUpdate);
    expect(await screen.findByRole('alert')).toHaveTextContent('Không nối được');
    await press('Đóng');
  });

  it('tự hỏi sau khi app mở xong, và chỉ nhắc một lần cho mỗi bản', async () => {
    vi.useFakeTimers();
    show();
    const stop = watchForUpdates();
    expect(updates.check).not.toHaveBeenCalled();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(screen.getAllByText('Đã có apivo 0.3.0').length).toBeGreaterThan(0);
    await act(() => vi.advanceTimersByTimeAsync(24 * 60 * 60 * 1000));
    expect(updates.check).toHaveBeenCalledTimes(2);
    expect(screen.queryByText('Đã có apivo 0.3.0')).toBeNull();
    stop();
  });

  it('tắt tự tìm thì không dùng tới mạng', async () => {
    vi.useFakeTimers();
    useSettings.setState({ checkUpdates: false });
    const stop = watchForUpdates();
    await vi.advanceTimersByTimeAsync(24 * 60 * 60 * 1000);
    expect(updates.check).not.toHaveBeenCalled();
    stop();
  });

  it('tự hỏi mà mất mạng thì không làm phiền', async () => {
    vi.useFakeTimers();
    updates.check.mockRejectedValue({ kind: 'offline', detail: '' });
    const stop = watchForUpdates();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(useUpdates.getState()).toMatchObject({ stage: 'idle', problem: null });
    stop();
  });
});
