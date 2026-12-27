import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { RunItemView } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport } from '../../../../tests/report';
import { itemInfo, openedRun, runEntry, runRow } from '../../../../tests/runs';
import { fillWorld } from '../../../../tests/world';
import { Detail } from './Detail';

const unanswered = (id: string) =>
  sendReport({
    id,
    response: null,
    error: {
      kind: 'unanswered',
      code: 'x',
      message: 'chưa trả lời: Mã',
      hint: null,
      barred: null,
      keystore: null,
    },
  });

it('đi nhanh sang dòng sau thì nút của dòng còn đang hiện vẫn chạy lại đúng dòng đó', async () => {
  const engine = fakeEngine({
    'run.item': ({ seq }) =>
      seq === 0
        ? { report: unanswered('một'), lines: [], bodySaved: false, data: [] }
        : new Promise<RunItemView>(() => {}),
  });
  fillWorld([{ id: 'xem', doc: { kind: 'request', ...blankRequest({ url: 'https://a.test' }) } }]);
  const opened = openedRun(1, {
    entry: runEntry(1, { targets: ['xem'] }),
    items: [itemInfo('xem')],
  });
  const rows = [runRow(0), runRow(1, { iteration: 1 })];
  const loaded = { ...opened, rows, version: 0, now: null };
  const shown = (row = rows[0] ?? runRow(0)) => <Detail tab="t" loaded={loaded} row={row} />;
  const { rerender } = render(shown());
  const fix = await screen.findByRole('button', { name: 'Trả lời rồi chạy lại dòng này' });
  rerender(shown(rows[1]));
  await userEvent.click(fix);
  await act(async () => {});
  await expect.poll(() => engine.paramsOf('run.start')).toHaveLength(1);
  expect(engine.paramsOf('run.start')[0]?.only).toEqual([{ item: 'xem', iteration: 0 }]);
});
