import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { blankConfig } from '../config';
import { changeTab, stateOf } from '../tab';
import { SavedRuns } from './SavedRuns';

beforeEach(() => {
  fakeEngine();
  const quick = blankConfig({ name: 'Nhanh', items: ['xem'], threads: 4 });
  fillWorld([
    {
      id: 'kho',
      open: true,
      doc: { kind: 'collection', ...blankCollection('Kho'), runs: [quick] },
    },
    { id: 'xem', parent: 'kho', doc: { kind: 'request', ...blankRequest({ name: 'Xem' }) } },
  ]);
  changeTab('kho', { targets: ['kho'], config: blankConfig() });
});

test('chọn cách chạy đã lưu thì lấy cả cấu hình lẫn những request của nó', async () => {
  render(<SavedRuns tab="kho" />);
  await userEvent.click(screen.getByRole('button', { name: 'Cách chạy đã lưu' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: /Nhanh/ }));
  expect(stateOf('kho')).toMatchObject({ targets: ['xem'], config: { threads: 4 } });
  expect(await screen.findByRole('button', { name: 'Nhanh' })).toBeVisible();
});

test('sửa cấu hình thì nút nói là đã sửa, và mời lưu lại', async () => {
  changeTab('kho', {
    targets: ['xem'],
    config: blankConfig({ name: 'Nhanh', items: ['xem'], threads: 2 }),
  });
  render(<SavedRuns tab="kho" />);
  await userEvent.click(screen.getByRole('button', { name: 'Nhanh · đã sửa' }));
  expect(await screen.findByRole('menuitem', { name: 'Lưu thay đổi vào “Nhanh”' })).toBeVisible();
});

test('không cho lưu hai cách chạy cùng tên', async () => {
  render(
    <>
      <SavedRuns tab="kho" />
      <DialogHost />
    </>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Cách chạy đã lưu' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Lưu thành cách chạy mới…' }));
  await userEvent.type(await screen.findByRole('textbox', { name: 'Tên' }), 'Nhanh');
  expect(screen.getByText('Tên này đã có rồi')).toBeVisible();
  expect(docOf('kho')?.doc).toMatchObject({ runs: [{ name: 'Nhanh' }] });
});
