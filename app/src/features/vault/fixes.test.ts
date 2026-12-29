import { expect, it } from 'vitest';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { barredFixes, barredRowFixes } from './fixes';

const barred = { name: 'Khóa', host: 'a.test:81', redirected: false };
const report = (extra: object = {}) =>
  sendReport({
    error: {
      kind: 'vaultHost',
      code: 'x',
      message: 'x',
      hint: null,
      barred,
      keystore: null,
      ...extra,
    },
  });

it('allow the host, then send again', async () => {
  const engine = fakeEngine({ 'request.send': () => sendReport() });
  fillWorld([
    { id: 'a', open: true, doc: { kind: 'request', ...blankRequest({ url: 'a.test' }) } },
  ]);
  const [allow] = barredFixes('a', report());
  expect(allow).toMatchObject({ label: 'Allow a.test:81 and send again', primary: true });
  allow?.run();
  await expect.poll(() => engine.paramsOf('request.send')).toHaveLength(1);
  expect(engine.paramsOf('vault.allow')).toEqual([{ name: 'Khóa', host: 'a.test:81' }]);
  const methods = engine.calls.map(({ method }) => method);
  expect(methods.indexOf('vault.allow')).toBeLessThan(methods.indexOf('request.send'));
});

it('while the list cannot be changed it does not send, and other errors offer no permission', async () => {
  const engine = fakeEngine({
    'vault.allow': () => {
      throw new EngineError({ code: 'invalid', message: 'hỏng', detail: null });
    },
  });
  barredFixes('a', report())[0]?.run();
  await expect.poll(() => engine.paramsOf('vault.allow')).toHaveLength(1);
  await new Promise((done) => setTimeout(done));
  expect(engine.paramsOf('request.send')).toEqual([]);
  expect(barredFixes('a', report({ kind: 'token', barred: null }))).toEqual([]);
});

const row = () => {
  let reruns = 0;
  return {
    run: async () => void reruns++,
    compose: async () => ({}) as never,
    count: () => reruns,
  };
};

it('a blocked row allows each host before rerunning that row', async () => {
  const engine = fakeEngine();
  fillWorld();
  const redo = row();
  const other = { name: 'Token', host: 'b.test', redirected: false };
  const steps = barredRowFixes({ ...report(), barred: [barred, other] }, redo);
  expect(steps.map(({ label }) => label)).toEqual([
    'Allow a.test:81 and rerun this row',
    'Allow b.test and rerun this row',
    'Open in the vault',
  ]);
  steps[1]?.run();
  await expect.poll(redo.count).toBe(1);
  expect(engine.paramsOf('vault.allow')).toEqual([{ name: 'Token', host: 'b.test' }]);
});

it('a locked vault unlocks then reruns; other errors offer nothing', async () => {
  const locked = report({ kind: 'vaultLocked', barred: null });
  const [unlock] = barredRowFixes(locked, row());
  expect(unlock?.label).toBe('Unlock the vault and rerun this row');
  expect(barredRowFixes(report({ kind: 'token', barred: null }), row())).toEqual([]);
  const [again] = barredRowFixes(sendReport({ lockedScript: true }), row());
  expect(again?.label).toBe('Unlock the vault and rerun this row');
});
