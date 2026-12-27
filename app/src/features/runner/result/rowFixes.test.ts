import { expect, it } from 'vitest';
import type { FailureKind } from '@/engine/api';
import { oauth } from '@/features/oauth';
import { register } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport } from '../../../../tests/report';
import { itemInfo, openedRun, runEntry, runRow } from '../../../../tests/runs';
import { fillWorld } from '../../../../tests/world';
import { rowFixes } from './rowFixes';

register(oauth);

const failed = (kind: FailureKind) =>
  sendReport({
    response: null,
    error: { kind, code: 'x', message: 'x', hint: null, barred: null, keystore: null },
  });

function labels(kind: FailureKind) {
  fakeEngine();
  fillWorld([{ id: 'xem', doc: { kind: 'request', ...blankRequest({ url: 'https://a.test' }) } }]);
  const opened = openedRun(1, {
    entry: runEntry(1, { targets: ['xem'] }),
    items: [itemInfo('xem')],
  });
  const loaded = { ...opened, rows: [], version: 0, now: null };
  const steps = rowFixes('t', loaded, runRow(0), failed(kind));
  return steps.map(({ label }) => label);
}

it('mỗi loại lỗi có việc làm tiếp ngay trên dòng', () => {
  expect(labels('unanswered')).toEqual(['Trả lời rồi chạy lại dòng này']);
  expect(labels('loginNeeded')).toEqual(['Đăng nhập rồi chạy lại dòng này', 'Mở Xác thực']);
  expect(labels('token')).toEqual(['Mở Xác thực']);
  expect(labels('connect')).toEqual([]);
});
