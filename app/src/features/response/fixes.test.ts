import { beforeEach, expect, it } from 'vitest';
import type { FailureKind } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { useSettings } from '@/state/settings';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { fixesFor } from './fixes';

let engine: FakeEngine;

const start = (url = 'HTTPS://a.test/b?https:') => {
  engine = fakeEngine({ 'request.send': () => sendReport() });
  const doc = { kind: 'request' as const, ...blankRequest({ url }) };
  fillWorld([{ id: 'a', open: true, doc }]);
};
beforeEach(() => start());

const fixes = (kind: FailureKind, code = '') =>
  fixesFor(
    'a',
    sendReport({
      error: { kind, code, message: 'hỏng', hint: null, barred: null, keystore: null },
    }),
  );
const sent = () => engine.paramsOf('request.send').map(({ request }) => request.doc);

it('bỏ kiểm tra chứng chỉ chỉ đổi cho request này, rồi gửi lại', async () => {
  fixes('certificate')[0]?.run();
  await expect.poll(sent).toMatchObject([{ settings: { verifyTls: false } }]);
  expect(useSettings.getState().send.verifyTls).toBe(true);
});

it('server không dùng TLS thì đổi đúng phần đầu của URL', async () => {
  fixes('notTls')[0]?.run();
  await expect.poll(sent).toMatchObject([{ url: 'http://a.test/b?https:' }]);
});

it('URL mở đầu bằng biến thì không có gì để đổi hộ', () => {
  start('{{gốc}}/b');
  expect(fixes('notTls')).toEqual([]);
});

it.each([
  ['timeout', { timeoutMs: 0 }],
  ['redirects', { followRedirects: false }],
  ['protocol', { lenientParsing: true }],
] as const)('%s sửa được bằng một nút', async (kind, settings) => {
  fixes(kind)[0]?.run();
  await expect.poll(sent).toMatchObject([{ settings }]);
});

it('cho phép file ở ngoài thì phải lưu cài đặt xong rồi mới gửi', async () => {
  fixes('outsideFile')[0]?.run();
  await expect.poll(sent).toHaveLength(1);
  const methods = engine.calls.map(({ method }) => method);
  expect(methods.indexOf('settings.change')).toBeGreaterThanOrEqual(0);
  expect(methods.indexOf('settings.change')).toBeLessThan(methods.indexOf('request.send'));
});

it('server từ chối nối thì không đổ cho proxy', () => {
  expect(fixes('connect', 'ECONNREFUSED')).toEqual([]);
  expect(fixes('connect', 'ETIMEDOUT')).toHaveLength(1);
  expect(docOf('a')?.dirty).toBe(false);
});
