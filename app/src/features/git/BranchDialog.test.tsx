import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { GitStatus } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { chooseBranch } from './BranchDialog';
import { useGit } from './state';

// Open dialogs live outside the rendered tree, so they would carry over to the next test.
afterEach(async () => {
  for (const button of screen.queryAllByRole('button', { name: 'Close', hidden: true })) {
    if (button.closest('[data-dialog]')) await userEvent.click(button);
  }
});

it('typing an exact branch name and Enter switches to that very branch', async () => {
  const branch = (name: string) => ({ name, current: false, remote: false });
  const engine = fakeEngine({
    'git.branches': () => [branch('domain'), branch('main-cu'), branch('main')],
  });
  fillWorld([]);
  useGit.setState({
    problem: { step: 'push', title: 'Chưa đẩy lên được', message: 'chuyện khác', trouble: null },
  });
  render(<DialogHost />);
  void chooseBranch();
  await screen.findByText('domain');
  // Errors of other actions are not this dialog's business.
  expect(screen.queryByText('chuyện khác')).toBeNull();
  await userEvent.keyboard('main{Enter}');
  expect(engine.paramsOf('git.switch')).toEqual([{ name: 'main', create: false }]);
});

it('asks before deleting an unmerged branch, offers the remote one too, and can undo', async () => {
  const engine = fakeEngine({
    'git.branches': () => [{ name: 'fix', current: false, remote: false }],
    'git.branchLoss': () => ({ unmerged: true, unmergedWithRemote: true, upstream: 'origin/fix' }),
    'git.deleteBranch': () => ({ head: 'abc', upstream: 'origin/fix', remoteHead: 'def' }),
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void chooseBranch();
  await userEvent.click(await screen.findByRole('button', { name: 'Delete branch fix' }));
  const dialog = await screen.findByRole('dialog', { name: 'Delete branch fix?' });
  expect(dialog).toHaveTextContent('not merged anywhere');
  await userEvent.click(screen.getByRole('checkbox', { name: /origin\/fix/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Delete branch' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(engine.paramsOf('git.deleteBranch')).toMatchObject([{ name: 'fix', remote: true }]);
  expect(engine.paramsOf('git.restoreBranch')).toMatchObject([
    { name: 'fix', head: 'abc', upstream: 'origin/fix', remoteHead: 'def' },
  ]);
});

const local = (name: string) => ({ name, current: false, remote: false });

function openWith(answers: Parameters<typeof fakeEngine>[0]) {
  const engine = fakeEngine(answers);
  fillWorld([]);
  useGit.setState({ problem: null, busy: null });
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void chooseBranch();
  return engine;
}

it('keeps the list on screen and moves the keyboard to the next branch after a delete', async () => {
  let names = ['a', 'b', 'c'];
  openWith({
    'git.branches': () => names.map(local),
    'git.branchLoss': () => ({ unmerged: false, unmergedWithRemote: false, upstream: null }),
    'git.deleteBranch': ({ name }) => {
      names = names.filter((one) => one !== name);
      return { head: 'abc', upstream: null, remoteHead: null };
    },
    'git.restoreBranch': () => {
      names = ['a', 'b', 'c'];
      return null;
    },
  });
  const trash = (name: string) => screen.findByRole('button', { name: `Delete branch ${name}` });
  (await trash('b')).focus();
  await userEvent.keyboard('{Enter}');
  await vi.waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Delete branch b' })).toBeNull(),
  );
  await vi.waitFor(async () => expect(await trash('c')).toHaveFocus());
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  act(() => useGit.setState(({ reads }) => ({ reads: reads + 1 })));
  await trash('b');
});

it('says a failure once, next to the list, until something else is typed', async () => {
  openWith({
    'git.branches': () => [local('a')],
    'git.status': () => ({ changes: [] }) as unknown as GitStatus,
    'git.switch': () => Promise.reject(new Error('Đang có file chưa commit')),
  });
  await userEvent.click(await screen.findByRole('button', { name: 'a' }));
  expect(await screen.findAllByText('Đang có file chưa commit')).toHaveLength(1);
  await userEvent.type(screen.getByRole('searchbox'), 'x');
  expect(screen.queryByText('Đang có file chưa commit')).toBeNull();
});

it('opens with its branches already listed, so it does not grow under the pointer', async () => {
  const engine = fakeEngine({
    'git.branches': () => [{ name: 'main', current: true, remote: false }],
  });
  fillWorld([]);
  render(<DialogHost />);
  // Two presses in a row are one dialog.
  void chooseBranch();
  void chooseBranch();
  await screen.findByRole('dialog', { name: 'Switch or create a branch' });
  expect(screen.getByText('main')).toBeInTheDocument();
  expect(engine.paramsOf('git.branches')).toHaveLength(1);
});
