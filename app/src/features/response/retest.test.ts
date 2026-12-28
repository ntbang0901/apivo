import { beforeEach, expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { clearReport, showReport, showReportOf, useSends } from '@/state/send';
import { fakeEngine } from '../../../tests/engine';
import { sendReport, testView } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { canRetest, retest } from './retest';

beforeEach(() => {
  fillWorld([
    { id: 'xem', open: true, doc: { kind: 'request', ...blankRequest({ name: 'View' }) } },
  ]);
  clearReport('xem');
});

test('chạy lại test không gọi lệnh gửi, và kết quả mới thay kết quả cũ', async () => {
  const before = sendReport();
  const after = { ...before, tests: [testView({ state: 'passed' })] };
  const engine = fakeEngine({ 'request.retest': () => after });
  showReport('xem', before);
  expect(canRetest('xem')).toBe(true);
  await retest('xem');
  expect(engine.calls.map(({ method }) => method)).toEqual(['request.retest']);
  expect(useSends.getState().reports.xem).toBe(after);
});

test('vừa gửi lại trong lúc chờ thì kết quả mới không bị đè', async () => {
  const newer = { ...sendReport(), id: 'moi' };
  fakeEngine({
    'request.retest': (params) => {
      showReport('xem', newer);
      return params.report;
    },
  });
  showReport('xem', sendReport());
  await retest('xem');
  expect(useSends.getState().reports.xem).toBe(newer);
});

test('kết quả nằm trong một lần chạy collection thì không chạy lại test ở đó được', () => {
  showReportOf('run kho', 'xem', sendReport());
  expect(canRetest('run kho')).toBe(false);
  clearReport('run kho');
});
