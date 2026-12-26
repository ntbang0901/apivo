import { beforeEach, expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { useTabs } from '@/state/tabs';
import * as notices from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { runCounts, runEntry } from '../../../tests/runs';
import { fillWorld } from '../../../tests/world';
import './notify';
import { startRun } from './start';
import { stateOf } from './tab';

let toast: ReturnType<typeof vi.spyOn>;
let notify: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  fillWorld();
  toast = vi.spyOn(notices, 'toast');
  notify = vi.spyOn(platform, 'notify').mockResolvedValue();
  vi.spyOn(document, 'hasFocus').mockReturnValue(true);
  useTabs.setState({ active: { type: 'run', id: 'kho' } });
});

const settled = () => new Promise((done) => setTimeout(done));

test('đang nhìn đúng lần chạy đó thì không báo, kể cả khi nó xong ngay lập tức', async () => {
  const engine = fakeEngine({
    'run.start': async () => {
      await Promise.resolve();
      engine.emit({ type: 'runEnded', entry: runEntry(7) });
      return runEntry(7);
    },
  });
  await startRun('kho', { targets: ['kho'], config: stateOf('kho').config });
  await settled();
  expect(toast).not.toHaveBeenCalled();
});

test('đang ở tab khác thì báo ở góc màn hình, app nằm nền thì nhờ hệ điều hành', async () => {
  const engine = fakeEngine();
  useTabs.setState({ active: null });
  const entry = runEntry(8, { counts: runCounts({ planned: 5, done: 5, failed: 2 }) });
  engine.emit({ type: 'runEnded', entry });
  await settled();
  expect(toast).toHaveBeenCalledWith(
    'Chạy xong “Kho”',
    expect.objectContaining({
      kind: 'warn',
      description: '2 request hỏng, đã chạy 5/5 request',
    }),
  );
  expect(notify).not.toHaveBeenCalled();
  vi.spyOn(document, 'hasFocus').mockReturnValue(false);
  engine.emit({ type: 'runEnded', entry });
  await settled();
  expect(notify).toHaveBeenCalledOnce();
});

test('người dùng tự dừng thì không cần báo', async () => {
  useTabs.setState({ active: null });
  fakeEngine().emit({ type: 'runEnded', entry: runEntry(9, { state: 'stopped' }) });
  await settled();
  expect(toast).not.toHaveBeenCalled();
});

test('monitor chạy theo giờ không báo "Chạy xong" mỗi lượt', async () => {
  useTabs.setState({ active: null });
  fakeEngine().emit({ type: 'runEnded', entry: runEntry(10, { monitor: 'm1' }) });
  await settled();
  expect(toast).not.toHaveBeenCalled();
});
