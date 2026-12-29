import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FileChange, GitStatus } from '@/engine/api';
import { useTyping } from '@/features/parts/typeInTerminal';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { GitView } from './GitView';
import { useGit } from './state';

const status = (extra: Partial<GitStatus> = {}): GitStatus => ({
  state: 'ready',
  branch: 'main',
  head: 'abc1234',
  upstream: null,
  ahead: 0,
  behind: 0,
  operation: null,
  changes: [],
  outside: 0,
  stagedOutside: 0,
  conflictsOutside: 0,
  remotes: [],
  ...extra,
});

const change = (name: string, own: boolean): FileChange => ({
  key: name,
  item: own ? name : null,
  kind: own ? 'request' : null,
  name,
  method: own ? 'GET' : null,
  trail: own ? ['Cửa hàng'] : [],
  action: 'changed',
  own,
  paths: [],
  parts: [],
  broken: false,
  unreadable: false,
});

function open(now: GitStatus) {
  const engine = fakeEngine({
    'git.status': () => now,
    'git.commit': ({ keys }) => ({ items: keys.length, id: 'def5678' }),
  });
  fillWorld([]);
  render(
    <>
      <GitView />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

beforeEach(() => useGit.setState({ status: null, problem: null, busy: null, toggled: [] }));

describe('khung Git', () => {
  it('a machine without git is told how to install it', async () => {
    open(status({ state: 'missing' }));
    expect(await screen.findByText('Git is not installed')).toBeVisible();
    expect(screen.getByText(/xcode-select --install/)).toBeVisible();
  });

  it('a folder that is not a repository can be initialized', async () => {
    const engine = open(status({ state: 'none' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Initialize Git' }));
    expect(engine.paramsOf('git.init')).toHaveLength(1);
  });

  it("commits only the app's files; other files must be chosen", async () => {
    const engine = open(
      status({ changes: [change('Tạo đơn', true), change('ghi-chu.txt', false)] }),
    );
    await userEvent.click(await screen.findByRole('button', { name: /Commit 1 item/ }));
    expect(engine.paramsOf('git.commit')).toEqual([
      { keys: ['Tạo đơn'], message: 'Update Tạo đơn' },
    ]);
  });

  it('an unnamed item can still be pointed out in the list, the question and the commit message', async () => {
    const engine = open(status({ changes: [{ ...change('', true), key: 'r', item: 'r' }] }));
    expect(await screen.findByText('Untitled')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Discard changes to Untitled' }));
    expect(
      await screen.findByRole('dialog', { name: 'Discard the changes to “Untitled”?' }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await userEvent.click(screen.getByRole('button', { name: /Commit 1 item/ }));
    expect(engine.paramsOf('git.commit')).toEqual([{ keys: ['r'], message: 'Update Untitled' }]);
  });

  it('with only unselected files it says what to choose', async () => {
    open(status({ changes: [change('ghi-chu.txt', false)] }));
    expect(await screen.findByText('Select what to commit.')).toBeVisible();
    await userEvent.click(
      screen.getByRole('checkbox', { name: 'Include ghi-chu.txt in the commit' }),
    );
    expect(screen.getByRole('button', { name: /Commit 1 item/ })).toBeEnabled();
  });

  it('in the middle of a merge it does not offer items to commit', async () => {
    open(
      status({ operation: 'merge', changes: [{ ...change('Tạo đơn', true), action: 'conflict' }] }),
    );
    expect(await screen.findByRole('button', { name: 'Resolve' })).toBeVisible();
    expect(screen.queryByText('Select what to commit.')).toBeNull();
  });

  it('when the pressed button disappears focus stays in the Git panel', async () => {
    let isCommitted = false;
    fakeEngine({
      'git.status': () => status({ changes: isCommitted ? [] : [change('Tạo đơn', true)] }),
      'git.commit': () => {
        isCommitted = true;
        return { items: 1, id: 'def5678' };
      },
    });
    fillWorld([]);
    render(<GitView />);
    (await screen.findByRole('textbox', { name: 'Commit message' })).focus();
    await userEvent.keyboard('xong{Meta>}{Enter}{/Meta}');
    const empty = await screen.findByText('No changes');
    expect(document.activeElement).not.toBe(document.body);
    expect(document.activeElement).toContainElement(empty);
  });

  it('while aborting a merge it does not say it is pulling', async () => {
    const engine = fakeEngine({
      'git.status': () => status({ operation: 'merge' }),
      'git.abort': () => new Promise<never>(() => {}),
    });
    fillWorld([]);
    render(
      <>
        <GitView />
        <DialogHost />
      </>,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Abort merge' }));
    await userEvent.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Abort merge' }),
    );
    expect(await screen.findByText('Merging…')).toBeVisible();
    expect(engine.paramsOf('git.abort')).toHaveLength(1);
  });

  it("saving the remote address unchanged keeps git's existing one", async () => {
    // The address shown in the interface has the user name and password removed; saving it back would lose
    // them.
    const engine = open(status({ remotes: [{ name: 'origin', url: 'https://git.test/kho.git' }] }));
    await userEvent.click(await screen.findByRole('button', { name: 'More Git actions' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Change the remote URL…' }));
    await userEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(screen.queryByText('Change the remote URL')).toBeNull());
    expect(engine.paramsOf('git.addRemote')).toEqual([]);
    expect(screen.queryByText('Remote origin is set')).toBeNull();
  });

  it('a broken file is not committed automatically', async () => {
    const broken = { ...change('Xóa đơn', true), broken: true, unreadable: true };
    const engine = open(status({ changes: [change('Tạo đơn', true), broken] }));
    await userEvent.click(await screen.findByRole('button', { name: /Commit 1 item/ }));
    expect(engine.paramsOf('git.commit')).toMatchObject([{ keys: ['Tạo đơn'] }]);
  });

  it('an unselected item stays unselected at the next commit', async () => {
    const all = [change('Tạo đơn', true), change('Xóa đơn', true)];
    let now = status({ changes: all });
    const engine = fakeEngine({
      'git.status': () => now,
      'git.commit': ({ keys }) => {
        now = status({ changes: all.filter(({ key }) => !keys.includes(key)) });
        return { items: keys.length, id: 'def5678' };
      },
    });
    fillWorld([]);
    render(<GitView />);
    await userEvent.click(
      await screen.findByRole('checkbox', { name: 'Include Xóa đơn in the commit' }),
    );
    await userEvent.click(screen.getByRole('button', { name: /Commit 1 item/ }));
    expect(await screen.findByRole('button', { name: /Commit 0 items/ })).toBeDisabled();
    expect(engine.paramsOf('git.commit')).toHaveLength(1);
  });

  it('not being signed in opens the terminal with the very command that failed', async () => {
    open(status({ remotes: [{ name: 'origin', url: 'https://git.test/kho.git' }] }));
    await screen.findByRole('button', { name: 'Push' });
    act(() =>
      useGit.setState({
        problem: { step: 'push', title: 'Chưa đẩy lên được', message: 'x', trouble: 'Auth' },
      }),
    );
    await userEvent.click(screen.getByRole('button', { name: 'Sign in from the terminal' }));
    expect(useTyping.getState().command).toBe('git push');
  });

  it('sync reports briefly in one message', async () => {
    const remotes = [{ name: 'origin', url: 'https://git.test/kho.git' }];
    fakeEngine({
      'git.status': () =>
        status({ remotes, upstream: 'origin/main', changes: [change('Tạo đơn', true)] }),
      'git.commit': () => ({ items: 1, id: 'def5678' }),
      'git.pull': () => ({ commits: 2, merged: 0, conflicts: 0 }),
      'git.push': () => ({ branch: 'main', remote: 'origin' }),
    });
    fillWorld([]);
    render(
      <>
        <GitView />
        <ToastHost />
      </>,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Sync' }));
    expect(await screen.findByText('Committed 1 item, pulled 2 commits, pushed')).toBeVisible();
    expect(screen.queryByText('Committed 1 item')).toBeNull();
  });

  it('says clearly that files outside the workspace are not in the commit', async () => {
    open(status({ outside: 3, stagedOutside: 1 }));
    expect(await screen.findByText(/3 changed files outside the workspace/)).toHaveTextContent(
      '1 of them is already staged; commits made here do not include it.',
    );
  });
});
