import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import type { ExportPlan } from '@/engine/api';
import { addEnglish, setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { blankCollection, blankRequest } from '@/state/blank';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { english } from './english';
import { type ExportRequest, openExport } from './open';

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
  blocked: false,
  omissions: [],
  unsaved: [],
  ...change,
});

const system = platform.hasSystemDialogs;
afterEach(() => {
  setLanguage('vi');
  platform.hasSystemDialogs = system;
  vi.restoreAllMocks();
});

function open(answers: Parameters<typeof fakeEngine>[0], request: ExportRequest = {}) {
  const engine = fakeEngine({
    'export.formats': () => [{ id: 'postman', options: [] }],
    ...answers,
  });
  fillWorld([{ id: 'c', doc: { kind: 'collection', ...blankCollection('Kho') } }]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  openExport(request);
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
    note: { code: 'linkOutside' as const },
  }));
  open({ 'export.plan': () => plan({ omissions: notes }) });
  fillWorld(
    notes.map(({ item, name }) => ({
      id: item,
      doc: { kind: 'request', ...blankRequest({ name }) },
    })),
  );
  // Cùng một lý do chỉ nói một lần, và danh sách dài được gấp lại.
  expect(await screen.findByText(/^Liên kết không đi theo/)).toBeVisible();
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(4);
  await userEvent.click(button('Xem thêm 4 chỗ'));
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(8);
});

test('thứ không nằm trong cây được gọi tên nhưng không phải là nút', async () => {
  const note = { code: 'itemNotWritten' as const, kind: 'monitor' };
  open({ 'export.plan': () => plan({ omissions: [{ item: 'm', name: 'Còn sống', note }] }) });
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByText('Còn sống')).toBeVisible();
  expect(dialog.queryByRole('button', { name: 'Còn sống' })).toBeNull();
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

test('mất liên lạc ngay từ đầu thì thử lại lấy được cả danh sách định dạng', async () => {
  let isLost = true;
  const orLost = <T,>(value: T): T => {
    if (isLost) throw new Error('không liên lạc được');
    return value;
  };
  open({
    'export.formats': () =>
      orLost([
        { id: 'postman', options: [] },
        { id: 's1post', options: [] },
      ]),
    'export.plan': () => orLost(plan()),
  });
  const dialog = await latest();
  await dialog.findByRole('alert');
  const format = dialog.getByRole('combobox', { name: 'Định dạng' });
  expect(format).toHaveTextContent('Postman v2.1');
  isLost = false;
  await userEvent.click(dialog.getByRole('button', { name: 'Thử lại' }));
  await dialog.findByText('a.json');
  await userEvent.click(format);
  expect(await screen.findByRole('option', { name: 'ZIP của apivo' })).toBeVisible();
});

test('vừa đổi lựa chọn thì chưa xuất được cho tới khi biết file mới trông ra sao', async () => {
  let answer = (_: ExportPlan) => {};
  const engine = open({
    'export.plan': ({ secrets }) =>
      secrets
        ? new Promise<ExportPlan>((resolve) => {
            answer = resolve;
          })
        : plan({ secrets: [{ item: 'c', name: 'Kho', variables: ['khoa'] }], isText: true }),
  });
  await userEvent.click(await screen.findByRole('checkbox', { name: 'Ghi cả giá trị bí mật' }));
  await waitFor(() =>
    expect(engine.paramsOf('export.plan').at(-1)).toMatchObject({ secrets: true }),
  );
  expect(button('Xuất kèm bí mật')).toBeDisabled();
  expect(button('Sao chép kèm bí mật')).toBeDisabled();
  answer(plan({ secrets: [{ item: 'c', name: 'Kho', variables: ['khoa'] }], isText: true }));
  await waitFor(() => expect(button('Xuất kèm bí mật')).toBeEnabled());
  expect(button('Sao chép kèm bí mật')).toBeEnabled();
});

test('chọn tiếng Anh thì câu về thứ không đi theo và nhãn chỗ viết thẳng cũng là tiếng Anh', async () => {
  addEnglish(english);
  setLanguage('en');
  open({
    'export.plan': () =>
      plan({
        plain: [{ item: 'r', name: 'C / R', pointer: '/auth/token', part: 'auth', field: 'token' }],
        omissions: [
          { item: 'f', name: 'C / F', note: { code: 'sharedHeaders' } },
          { item: 'r', name: 'C / R', note: { code: 'savedBodies', count: 1 } },
        ],
      }),
  });
  // Hộp thoại của những test trước còn mở, nên chỉ xét hộp mới nhất.
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByText('· auth: token')).toBeVisible();
  expect(dialog.getByText(/Headers set here are written into each request/)).toBeVisible();
  expect(dialog.getByText(/1 other saved body stays behind/)).toBeVisible();
});

test('biến toàn cục được gọi đúng tên ở chỗ viết thẳng và chỗ không đi theo', async () => {
  open({
    'export.plan': () =>
      plan({
        plain: [
          {
            item: 'globals',
            name: 'globals',
            pointer: '/variables/0/value',
            part: 'variable',
            field: 'token',
          },
        ],
        omissions: [{ item: 'globals', name: 'globals', note: { code: 'environmentLook' } }],
      }),
  });
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByRole('button', { name: 'Biến toàn cục' })).toBeVisible();
  expect(dialog.getByText('· biến token').parentElement).toHaveTextContent('Biến toàn cục');
});

test('workspace chặn thì chưa xuất được, cất vào biến ngay tại đây rồi tính lại', async () => {
  const state = { isMoved: false };
  const engine = open({
    'export.plan': () =>
      state.isMoved
        ? plan()
        : plan({
            blocked: true,
            plain: [
              {
                item: 'r',
                name: 'C / R',
                pointer: '/description',
                part: 'text',
                field: '',
                from: 4,
              },
            ],
          }),
    'scan.move': () => {
      state.isMoved = true;
      return { moved: [{ name: 'github_pat', places: 1 }], items: [], left: [], undo: '1' };
    },
  });
  const dialog = await latest();
  expect(await dialog.findByText(/đang chặn, nên xử lý xong mới xuất được/)).toBeVisible();
  expect(dialog.getByRole('button', { name: 'Xuất' })).toBeDisabled();
  await userEvent.click(dialog.getByRole('button', { name: 'Cất vào biến bí mật' }));
  await waitFor(() => expect(dialog.getByRole('button', { name: 'Xuất' })).toBeEnabled());
  expect(engine.paramsOf('scan.move')).toEqual([
    {
      drafts: [],
      places: [{ item: 'r', pointer: '/description', from: 4 }],
      target: { kind: 'variable' },
    },
  ]);
});

/** Hộp thoại của những test trước còn mở, nên chỉ xét hộp mới nhất. */
async function latest() {
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  return within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
}

test('nhiều nơi có bí mật cùng tên thì nói rõ của nơi nào, và quá nhiều thì chỉ kể vài tên', async () => {
  const token = (item: string, name: string) => ({ item, name, variables: ['token'] });
  const many = Array.from({ length: 30 }, (_, at) => `khoa${at}`);
  let secrets = [token('a', 'Máy tôi'), token('b', 'Production'), token('globals', 'globals')];
  open({ 'export.plan': () => plan({ secrets }) });
  const dialog = await latest();
  expect(await dialog.findByText(/^3 giá trị bí mật không nằm trong file/)).toHaveTextContent(
    'token (Máy tôi); token (Production); token (Biến toàn cục).',
  );
  secrets = [{ item: 'a', name: 'Kho', variables: many }];
  await userEvent.click(dialog.getByRole('checkbox', { name: 'Ghi cả giá trị bí mật' }));
  expect(await dialog.findByText(/khoa11 và 18 biến nữa/)).toHaveTextContent('30 giá trị bí mật');
});

test('chuyển sang xuất toàn bộ thì tên hộp thoại đổi theo', async () => {
  const engine = open({ 'export.plan': () => plan() }, { items: ['c'], canWiden: true });
  const dialog = await latest();
  expect(dialog.getByRole('heading', { name: 'Xuất “Kho”' })).toBeVisible();
  await userEvent.click(dialog.getByRole('radio', { name: 'Toàn bộ dữ liệu' }));
  expect(dialog.getByRole('heading', { name: 'Xuất toàn bộ dữ liệu' })).toBeVisible();
  await waitFor(() => expect(engine.paramsOf('export.plan').at(-1)).not.toHaveProperty('items'));
  await userEvent.click(dialog.getByRole('radio', { name: 'Mục đang mở' }));
  expect(dialog.getByRole('heading', { name: 'Xuất “Kho”' })).toBeVisible();
});
