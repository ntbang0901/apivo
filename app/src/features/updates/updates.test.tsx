import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type AppNews, adoptPlatform, platform } from '@/platform';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { appSettings } from '../../../tests/world';
import { askForUpdate } from './open';
import { checkForUpdate, useUpdates } from './state';
import { UpdateButton } from './UpdateButton';
import { UpdatePanel } from './UpdatePanel';

import { update } from './update';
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

function show(seen = true) {
  render(
    <>
      {seen && <UpdatePanel />}
      <UpdateButton />
      <DialogHost />
      <ToastHost />
    </>,
  );
}

const button = (name: string) => screen.getByRole('button', { name });
const press = (name: string) => userEvent.click(button(name));
/** A download left unfinished, succeeding or failing when the test says. */
function holdInstall() {
  const held = { report: (_percent: number) => {}, finish: () => {}, fail: (_why: unknown) => {} };
  updates.install.mockImplementation((onProgress: (percent: number) => void) => {
    held.report = onProgress;
    return new Promise<void>((done, fail) => {
      held.finish = done;
      held.fail = fail;
    });
  });
  return held;
}

describe('updating the app', () => {
  it('with no new version the title bar gains nothing', () => {
    show(false);
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('pressing check, the panel says it is checking and then the result, without a dialog', async () => {
    updates.check.mockResolvedValue(null);
    show();
    await press('Check now');
    expect(screen.getByRole('status')).toHaveTextContent('Checking for updates…');
    expect(button('Check now')).toBeDisabled();
    expect(await screen.findByText('apivo is up to date')).toBeInTheDocument();
    expect(button('Check again')).toBeEnabled();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('answered at once, the checking sentence still stays long enough to read', async () => {
    vi.useFakeTimers();
    updates.check.mockResolvedValue(null);
    show();
    await act(async () => button('Check now').click());
    await act(() => vi.advanceTimersByTimeAsync(400));
    expect(screen.getByRole('status')).toHaveTextContent('Checking for updates…');
    await act(() => vi.advanceTimersByTimeAsync(400));
    expect(screen.getByRole('status')).toHaveTextContent('is up to date');
  });

  it('with a new version you can read what is new, download and reopen, all with one button that does not move', async () => {
    const held = holdInstall();
    show();
    await act(checkForUpdate);
    const main = await screen.findByRole('button', { name: 'Download and install' });
    expect(await screen.findByText('Faster search')).toBeInTheDocument();
    expect(updates.install).not.toHaveBeenCalled();
    await userEvent.click(main);
    act(() => held.report(42));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    expect(screen.getByText('Faster search')).toBeInTheDocument();
    act(() => held.report(41));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    act(() => held.report(100));
    expect(screen.getByRole('status')).toHaveTextContent('Installing apivo 0.3.0 beta');
    await act(async () => held.finish());
    expect(button('Restart now')).toBe(main);
    await userEvent.click(main);
    expect(updates.restart).toHaveBeenCalledOnce();
    expect(screen.getByRole('status')).toHaveTextContent('Restarting');
    expect(main).toBeDisabled();
    expect(screen.queryByText('apivo 0.3.0 beta is ready')).toBeNull();
  });

  it('working on something else while downloading, you are told when done', async () => {
    const held = holdInstall();
    show(false);
    await act(checkForUpdate);
    let done = Promise.resolve();
    act(() => {
      done = update();
      held.report(7);
    });
    expect(button('7%')).toBeInTheDocument();
    await act(async () => {
      held.finish();
      await done;
    });
    expect((await screen.findAllByText('apivo 0.3.0 beta is ready')).length).toBeGreaterThan(0);
    await press('Restart to update');
    expect(updates.restart).toHaveBeenCalledOnce();
  });

  it('a failed download says why right there and offers a retry', async () => {
    updates.install.mockRejectedValueOnce({ kind: 'untrusted', detail: 'bad signature' });
    show();
    await act(checkForUpdate);
    await userEvent.click(await screen.findByRole('button', { name: 'Download and install' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('not signed by');
    await press('Try again');
    expect(await screen.findByRole('button', { name: 'Restart now' })).toBeInTheDocument();
  });

  it('offline while checking says so and can be retried', async () => {
    updates.check.mockRejectedValueOnce({ kind: 'offline', detail: '' });
    show();
    await press('Check now');
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not reach the release server',
    );
    await press('Try again');
    expect(await screen.findByRole('button', { name: 'Download and install' })).toBeInTheDocument();
  });

  it('the title bar button opens the dialog, and closing while downloading keeps downloading', async () => {
    const held = holdInstall();
    show(false);
    await act(checkForUpdate);
    await press('Update');
    const dialog = await screen.findByRole('dialog', { name: 'App updates' });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Download and install' }));
    act(() => held.report(12));
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(button('12%')).toBeInTheDocument();
    await act(async () => held.finish());
    expect(button('Restart to update')).toBeInTheDocument();
  });

  it('with the panel open on the About page no dialog is added', async () => {
    show();
    await act(async () => askForUpdate());
    expect(await screen.findByText('Faster search')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('checks on its own after the app opens, the reminder stays until pressed, once per version', async () => {
    vi.useFakeTimers();
    show(false);
    const stop = watchForUpdates();
    expect(updates.check).not.toHaveBeenCalled();
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    const notice = screen.getByRole('region', { name: 'Notifications' });
    expect(within(notice).getAllByText('apivo 0.3.0 beta is available').length).toBeGreaterThan(0);
    await act(async () => within(notice).getByRole('button', { name: 'Update' }).click());
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(screen.getByRole('dialog', { name: 'App updates' })).toBeInTheDocument();
    expect(within(notice).queryByRole('button', { name: 'Update' })).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(4 * 60 * 60 * 1000));
    expect(updates.check).toHaveBeenCalledTimes(2);
    expect(within(notice).queryByRole('button', { name: 'Update' })).toBeNull();
    stop();
  });

  it('a machine just woken checks as soon as you return to the window', async () => {
    vi.useFakeTimers();
    updates.check.mockResolvedValue(null);
    const stop = watchForUpdates();
    window.dispatchEvent(new Event('focus'));
    expect(updates.check).not.toHaveBeenCalled();
    vi.setSystemTime(Date.now() + 5 * 60 * 60 * 1000);
    window.dispatchEvent(new Event('focus'));
    expect(updates.check).toHaveBeenCalledOnce();
    stop();
  });

  it('with automatic checking off the network is not used', async () => {
    vi.useFakeTimers();
    useSettings.setState({ checkUpdates: false });
    const stop = watchForUpdates();
    await vi.advanceTimersByTimeAsync(24 * 60 * 60 * 1000);
    expect(updates.check).not.toHaveBeenCalled();
    stop();
  });

  it('an automatic check offline does not bother the user', async () => {
    vi.useFakeTimers();
    updates.check.mockRejectedValue({ kind: 'offline', detail: '' });
    const stop = watchForUpdates();
    await vi.advanceTimersByTimeAsync(11_000);
    expect(useUpdates.getState()).toMatchObject({ stage: 'idle', problem: null });
    stop();
  });
});
