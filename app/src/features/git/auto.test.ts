import { render, screen } from '@testing-library/react';
import { createElement } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FileChange, GitStatus, Pulled } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { editDoc } from '@/state/docs';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { isDialogOpen } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { AUTO_KEY, type Auto, NO_AUTO, run } from './auto';
import { useGit } from './state';

const change: FileChange = {
  key: 'r1',
  item: 'r1',
  kind: 'request',
  name: 'Tạo đơn',
  method: 'GET',
  trail: [],
  action: 'changed',
  own: true,
  paths: [],
  parts: [],
  broken: false,
  unreadable: false,
};

const ready: GitStatus = {
  state: 'ready',
  branch: 'main',
  head: 'abc1234',
  upstream: 'origin/main',
  ahead: 0,
  behind: 0,
  operation: null,
  changes: [change],
  outside: 0,
  stagedOutside: 0,
  conflictsOutside: 0,
  remotes: [{ name: 'origin', url: 'https://git.test/kho.git' }],
};

const still: GitStatus = { ...ready, changes: [] };

function open(pulled: Pulled, auto: Partial<Auto> = { sync: true }) {
  const engine = fakeEngine({
    'git.status': () => ready,
    'git.commit': () => ({ items: 1, id: 'def5678' }),
    'git.pull': () => pulled,
    'git.push': () => ({ branch: 'main', remote: 'origin' }),
  });
  fillWorld([]);
  useSession.setState({ phase: 'open' });
  useGit.setState({ status: ready, problem: null, busy: null, toggled: [] });
  remember(AUTO_KEY, { ...NO_AUTO, ...auto });
  const steps = () =>
    engine.calls.map(({ method }) => method).filter((method) => /commit|pull|push/.test(method));
  return steps;
}

/** Each call is one hour after the previous one. */
let clock = Date.now();
const later = () => (clock += 60 * 60_000);
const quiet: Pulled = { commits: 0, merged: 0, conflicts: 0 };

beforeEach(() => remember(AUTO_KEY, NO_AUTO));

describe('automatic sync', () => {
  it('does nothing by itself until turned on', async () => {
    const steps = open(quiet, {});
    await run(later());
    expect(steps()).toEqual([]);
  });

  it('when due it commits, pulls, then pushes', async () => {
    const steps = open(quiet);
    await run(later());
    expect(steps()).toEqual(['git.commit', 'git.pull', 'git.push']);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(true);
  });

  it('waits while an item to commit is half edited, without popping up a question', async () => {
    const steps = open(quiet);
    const doc = { kind: 'request' as const, ...blankRequest({ url: 'https://a.test' }) };
    fillWorld([{ id: 'r1', open: true, doc }]);
    editDoc('r1', { url: 'https://moi.test' });
    await run(later());
    expect(steps()).toEqual([]);
    expect(isDialogOpen()).toBe(false);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(true);
  });

  it('offline it waits for next time, without turning off or popping up errors', async () => {
    open(quiet);
    fakeEngine({
      'git.status': () => ready,
      'git.commit': () => ({ items: 1, id: 'def5678' }),
      'git.pull': () => {
        throw new EngineError({
          code: 'refused',
          message: 'không nối được',
          detail: { trouble: 'Network' },
        });
      },
    });
    render(createElement(ToastHost));
    await run(later());
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(true);
    expect(useGit.getState().problem?.trouble).toBe('Network');
    expect(screen.queryByText('Could not pull')).toBeNull();
  });

  it('not signed in, it turns itself off and says why', async () => {
    open(quiet, { fetch: true });
    fakeEngine({
      'git.status': () => ready,
      'git.fetch': () => {
        throw new EngineError({
          code: 'refused',
          message: 'chưa đăng nhập',
          detail: { trouble: 'Auth' },
        });
      },
    });
    render(createElement(ToastHost));
    await run(later());
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).fetch).toBe(false);
    expect(await screen.findByText('Auto fetch was turned off')).toBeVisible();
  });

  it('with no changes it does not push and stays quiet', async () => {
    const steps = open(quiet);
    const engine = fakeEngine({ 'git.status': () => still, 'git.pull': () => quiet });
    useGit.setState({ status: still });
    render(createElement(ToastHost));
    await run(later());
    expect(steps()).toEqual([]);
    expect(engine.paramsOf('git.pull')).toHaveLength(1);
    expect(engine.paramsOf('git.push')).toEqual([]);
    expect(screen.queryByText('Already up to date')).toBeNull();
  });

  it('on a conflict it does not push and turns itself off', async () => {
    const steps = open({ commits: 1, merged: 0, conflicts: 1 });
    await run(later());
    expect(steps()).toEqual(['git.commit', 'git.pull']);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(false);
  });
});
