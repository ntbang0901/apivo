import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import type { ExportPlan } from '@/engine/api';
import { platform } from '@/platform';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openExport } from './open';

const plan = (change: Partial<ExportPlan> = {}): ExportPlan => ({
  files: [
    { name: 'a.json', size: 10 },
    { name: 'b.json', size: 20 },
  ],
  fileName: 'Kho.zip',
  zipName: 'Kho.zip',
  archive: false,
  isText: false,
  secrets: [],
  localValues: 0,
  plain: [],
  omissions: [],
  unsaved: [],
  ...change,
});

const system = platform.hasSystemDialogs;
afterEach(() => {
  platform.hasSystemDialogs = system;
  vi.restoreAllMocks();
});

function open(answers: Parameters<typeof fakeEngine>[0]) {
  const engine = fakeEngine({
    'export.formats': () => [{ id: 'postman', options: [] }],
    ...answers,
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  openExport({});
  return engine;
}

const button = (name: string) => screen.getByRole('button', { name });

test('ghi vào thư mục đang có file trùng tên thì hỏi trước khi thay', async () => {
  vi.spyOn(platform, 'pickFolder').mockResolvedValue('/ra');
  const engine = open({
    'export.plan': () => plan(),
    'export.write': ({ overwrite }) => ({ clashes: overwrite ? [] : ['a.json'] }),
  });
  await userEvent.click(await screen.findByRole('radio', { name: 'Các file trong một thư mục' }));
  await userEvent.click(button('Xuất'));
  expect(await screen.findByRole('dialog', { name: 'Thay 1 file đang có?' })).toBeVisible();
  expect(engine.paramsOf('export.write')).toHaveLength(1);
  await userEvent.click(button('Thay file'));
  await screen.findByText('Đã xuất');
  expect(engine.paramsOf('export.write').at(-1)).toMatchObject({
    path: '/ra',
    asZip: false,
    overwrite: true,
  });
});

test('mở được thư mục chứa file chỉ khi app có hộp chọn file của hệ điều hành', async () => {
  platform.hasSystemDialogs = true;
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/ra/Kho.zip');
  const reveal = vi.spyOn(platform, 'reveal').mockResolvedValue();
  const engine = open({
    'export.plan': () => plan(),
    'export.write': () => ({ clashes: [] }),
  });
  await userEvent.click(await screen.findByRole('button', { name: 'Xuất' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Mở thư mục chứa file' }));
  expect(reveal).toHaveBeenCalledWith('/ra/Kho.zip');
  // Hộp lưu của hệ điều hành đã hỏi trước khi đè.
  expect(engine.paramsOf('export.write')[0]).toMatchObject({ asZip: true, overwrite: true });
});

test('chỗ không chuyển được và chỗ viết thẳng đều dẫn tới phần tử', async () => {
  const notes = Array.from({ length: 8 }, (_, at) => ({
    item: `r${at}`,
    name: `Kho / ${at}`,
    text: 'liên kết không đi theo',
  }));
  open({ 'export.plan': () => plan({ omissions: notes }) });
  // Cùng một lý do chỉ nói một lần, và danh sách dài được gấp lại.
  expect(await screen.findByText('Liên kết không đi theo')).toBeVisible();
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(4);
  await userEvent.click(button('Xem thêm 4 chỗ'));
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(8);
});

test('không đọc được thì nói vì sao và thử lại được', async () => {
  let isBroken = true;
  open({
    'export.plan': () => {
      if (isBroken) throw new Error('không thấy thư mục');
      return plan();
    },
  });
  expect(await screen.findByRole('alert')).toHaveTextContent('Không thấy thư mục');
  expect(button('Xuất')).toBeDisabled();
  isBroken = false;
  await userEvent.click(button('Thử lại'));
  expect(await screen.findByText('a.json')).toBeVisible();
  expect(button('Xuất')).toBeEnabled();
});

test('vừa đổi lựa chọn thì chưa xuất được cho tới khi biết file mới trông ra sao', async () => {
  let answer = (_: ExportPlan) => {};
  const engine = open({
    'export.plan': ({ secrets }) =>
      secrets
        ? new Promise<ExportPlan>((resolve) => {
            answer = resolve;
          })
        : plan({ secrets: ['khoa'], isText: true }),
  });
  await userEvent.click(await screen.findByRole('checkbox', { name: 'Ghi cả giá trị bí mật' }));
  await waitFor(() =>
    expect(engine.paramsOf('export.plan').at(-1)).toMatchObject({ secrets: true }),
  );
  expect(button('Xuất kèm bí mật')).toBeDisabled();
  expect(button('Sao chép')).toBeDisabled();
  answer(plan({ secrets: ['khoa'], isText: true }));
  await waitFor(() => expect(button('Xuất kèm bí mật')).toBeEnabled());
  expect(button('Sao chép')).toBeEnabled();
});
