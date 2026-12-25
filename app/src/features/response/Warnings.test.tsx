import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { Warnings } from './Warnings';

test('khai báo được biến còn thiếu ngay từ lời nhắc', async () => {
  const engine = fakeEngine();
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
  const report = sendReport({
    warnings: ['biến "địa_chỉ" chưa có giá trị'],
    missingVariables: ['địa_chỉ'],
  });
  render(
    <>
      <Warnings id="a" report={report} />
      <DialogHost />
    </>,
  );

  await userEvent.click(screen.getByRole('button', { name: 'Khai báo địa_chỉ' }));
  await userEvent.type(await screen.findByLabelText('Giá trị trong biến toàn cục'), 'a.vn');
  await userEvent.keyboard('{Enter}');

  await expect
    .poll(() => engine.paramsOf('variables.set'))
    .toEqual([{ scope: 'globals', name: 'địa_chỉ', value: 'a.vn', secret: false }]);
});
