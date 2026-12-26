import { beforeEach, describe, expect, it } from 'vitest';
import type { FileChange, GitStatus, Pulled } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { editDoc } from '@/state/docs';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { isDialogOpen } from '@/ui/dialogs';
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

const later = () => Date.now() + 60 * 60_000;
const quiet: Pulled = { commits: 0, merged: 0, conflicts: 0 };

beforeEach(() => remember(AUTO_KEY, NO_AUTO));

describe('tự đồng bộ', () => {
  it('chưa bật thì không tự làm gì', async () => {
    const steps = open(quiet, {});
    await run(later());
    expect(steps()).toEqual([]);
  });

  it('tới giờ thì commit, lấy về rồi đẩy lên', async () => {
    const steps = open(quiet);
    await run(later());
    expect(steps()).toEqual(['git.commit', 'git.pull', 'git.push']);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(true);
  });

  it('mục sắp commit còn đang sửa dở thì đợi, không bật hộp hỏi', async () => {
    const steps = open(quiet);
    const doc = { kind: 'request' as const, ...blankRequest({ url: 'https://a.test' }) };
    fillWorld([{ id: 'r1', open: true, doc }]);
    editDoc('r1', { url: 'https://moi.test' });
    await run(later() * 2);
    expect(steps()).toEqual([]);
    expect(isDialogOpen()).toBe(false);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(true);
  });

  it('gặp xung đột thì không đẩy lên và tự tắt', async () => {
    const steps = open({ commits: 1, merged: 0, conflicts: 1 });
    await run(later() * 3);
    expect(steps()).toEqual(['git.commit', 'git.pull']);
    expect(recall<Auto>(AUTO_KEY, NO_AUTO).sync).toBe(false);
  });
});
