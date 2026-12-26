import { expect, it } from 'vitest';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { barredFixes } from './fixes';

const barred = { name: 'Khóa', host: 'a.test:81', redirected: false };
const report = (extra: object = {}) =>
  sendReport({
    error: { kind: 'vaultHost', code: 'x', message: 'x', hint: null, barred, ...extra },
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
