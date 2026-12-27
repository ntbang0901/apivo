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

it('cho phép máy đó xong rồi mới gửi lại', async () => {
  const engine = fakeEngine({ 'request.send': () => sendReport() });
  fillWorld([
    { id: 'a', open: true, doc: { kind: 'request', ...blankRequest({ url: 'a.test' }) } },
  ]);
  const [allow] = barredFixes('a', report());
  expect(allow).toMatchObject({ label: 'Cho phép a.test:81 rồi gửi lại', primary: true });
  allow?.run();
  await expect.poll(() => engine.paramsOf('request.send')).toHaveLength(1);
  expect(engine.paramsOf('vault.allow')).toEqual([{ name: 'Khóa', host: 'a.test:81' }]);
  const methods = engine.calls.map(({ method }) => method);
  expect(methods.indexOf('vault.allow')).toBeLessThan(methods.indexOf('request.send'));
});

it('chưa đổi được danh sách thì không gửi, và lỗi khác thì không mời cho phép', async () => {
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

it('dòng bị chặn thì cho phép từng máy xong mới chạy lại đúng dòng đó', async () => {
  const engine = fakeEngine();
  fillWorld();
  const redo = row();
  const other = { name: 'Token', host: 'b.test', redirected: false };
  const steps = barredRowFixes({ ...report(), barred: [barred, other] }, redo);
  expect(steps.map(({ label }) => label)).toEqual([
    'Cho phép a.test:81 rồi chạy lại dòng này',
    'Cho phép b.test rồi chạy lại dòng này',
    'Mở trong két',
  ]);
  steps[1]?.run();
  await expect.poll(redo.count).toBe(1);
  expect(engine.paramsOf('vault.allow')).toEqual([{ name: 'Token', host: 'b.test' }]);
});

it('két khóa thì mở khóa rồi chạy lại, lỗi khác không mời gì', async () => {
  const locked = report({ kind: 'vaultLocked', barred: null });
  const [unlock] = barredRowFixes(locked, row());
  expect(unlock?.label).toBe('Mở khóa két rồi chạy lại dòng này');
  expect(barredRowFixes(report({ kind: 'token', barred: null }), row())).toEqual([]);
  const [again] = barredRowFixes(sendReport({ lockedScript: true }), row());
  expect(again?.label).toBe('Mở khóa két rồi chạy lại dòng này');
});
