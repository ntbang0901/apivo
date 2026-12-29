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

test('looking right at that run it says nothing, even if it finishes at once', async () => {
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

test('on another tab it notifies at the corner; with the app in the background it asks the operating system', async () => {
  const engine = fakeEngine();
  useTabs.setState({ active: null });
  const entry = runEntry(8, { counts: runCounts({ planned: 5, done: 5, failed: 2 }) });
  engine.emit({ type: 'runEnded', entry });
  await settled();
  expect(toast).toHaveBeenCalledWith(
    '“Kho” finished',
    expect.objectContaining({
      kind: 'warn',
      description: '2 requests failed, 5/5 requests ran',
    }),
  );
  expect(notify).not.toHaveBeenCalled();
  vi.spyOn(document, 'hasFocus').mockReturnValue(false);
  engine.emit({ type: 'runEnded', entry });
  await settled();
  expect(notify).toHaveBeenCalledOnce();
});

test('stopped by the user, no notice needed', async () => {
  useTabs.setState({ active: null });
  fakeEngine().emit({ type: 'runEnded', entry: runEntry(9, { state: 'stopped' }) });
  await settled();
  expect(toast).not.toHaveBeenCalled();
});

test('scheduled monitor runs do not say "Run finished" every time', async () => {
  useTabs.setState({ active: null });
  fakeEngine().emit({ type: 'runEnded', entry: runEntry(10, { monitor: 'm1' }) });
  await settled();
  expect(toast).not.toHaveBeenCalled();
});
