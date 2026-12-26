import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { Warnings } from './Warnings';

let engine: FakeEngine;
beforeEach(() => {
  engine = fakeEngine();
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
});

function show(...names: string[]) {
  const warnings = [`biến chưa khai báo: ${names.join(', ')}`];
  const report = sendReport({ warnings, missingVariables: names });
  render(
    <>
      <Warnings id="a" report={report} />
      <DialogHost />
    </>,
  );
}

test('khai báo được biến còn thiếu ngay từ lời nhắc', async () => {
  show('địa_chỉ');
  await userEvent.click(screen.getByRole('button', { name: 'Khai báo địa_chỉ' }));
  await userEvent.type(await screen.findByLabelText('Giá trị trong biến toàn cục'), 'a.vn');
  await userEvent.keyboard('{Enter}');

  await expect
    .poll(() => engine.paramsOf('variables.keep'))
    .toEqual([{ scope: 'globals', name: 'địa_chỉ', value: 'a.vn', secret: false }]);
});

test('biến có tên như bí mật thì mặc định giữ bí mật, giá trị đang gõ cũng được che', async () => {
  show('api_key');
  await userEvent.click(screen.getByRole('button', { name: 'Khai báo api_key' }));
  const field = await screen.findByLabelText('Giá trị trong biến toàn cục');
  expect(field).toHaveAttribute('type', 'password');
  await userEvent.type(field, 'k-1{Enter}');
  await expect
    .poll(() => engine.paramsOf('variables.keep'))
    .toEqual([{ scope: 'globals', name: 'api_key', value: 'k-1', secret: true }]);
});

test('thiếu mấy chục biến thì lời nhắc vẫn gọn', async () => {
  show(...Array.from({ length: 60 }, (_, index) => `bien_${index}`));
  expect(screen.getAllByRole('button', { name: /^Khai báo/ })).toHaveLength(3);
  expect(screen.queryByText(/bien_59/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: /Hiện hết/ }));
  expect(screen.getByText(/bien_59/)).toBeVisible();
});
