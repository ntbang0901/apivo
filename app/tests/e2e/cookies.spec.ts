import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

const ok = (page: Page) => page.getByText('200 OK', { exact: true }).filter({ visible: true });
const row = (page: Page, name: string) =>
  page
    .getByRole('row')
    .filter({ has: page.getByRole('textbox', { name: `Giá trị của ${name}`, exact: true }) });
const value = (page: Page, name: string) =>
  page.getByRole('textbox', { name: `Giá trị của ${name}`, exact: true });

async function sendNew(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(ok(page)).toBeVisible();
}

test('đăng nhập nhận cookie, sửa trong kho rồi gửi thì server nhận giá trị mới', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await expect(value(page, 'session')).toHaveValue('s-1');
  await expect(row(page, 'session').getByText('Theo phiên')).toBeVisible();
  await expect(row(page, 'session').getByRole('checkbox', { name: /HttpOnly/ })).toBeChecked();

  await value(page, 'session').fill('a;b');
  await value(page, 'session').press('Enter');
  await expect(row(page, 'session').getByRole('alert')).toBeVisible();
  await value(page, 'session').press('Escape');
  await expect(value(page, 'session')).toHaveValue('s-1');

  await value(page, 'session').fill('s-moi');
  await value(page, 'session').press('Enter');
  const name = row(page, 'session').getByRole('textbox', { name: 'Tên', exact: true });
  await name.fill('phien');
  await name.press('Enter');
  await expect(value(page, 'phien')).toHaveValue('s-moi');
  await expect(row(page, 'phien').getByRole('textbox', { name: 'Tên', exact: true })).toBeFocused();

  await sendNew(page, `${server.url}/echo`);
  const sent = String(server.received.at(-1)?.headers.cookie).split('; ').toSorted();
  expect(sent).toEqual(['phien=s-moi', 'theme=dark']);
});

test('xóa một cookie, xóa cả kho, rồi hoàn tác', async ({ openApp, server }) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await page.getByRole('button', { name: 'Xóa theme' }).click();
  await expect(value(page, 'theme')).toHaveCount(0);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(value(page, 'theme')).toHaveValue('dark');

  await page.getByRole('button', { name: 'Xóa hết' }).click();
  await expect(page.getByText('Kho cookie đang trống')).toBeVisible();
  await sendNew(page, `${server.url}/echo`);
  expect(server.received.at(-1)?.headers.cookie).toBeUndefined();
  await page.keyboard.press('Meta+w');
  await page.getByRole('button', { name: 'Không lưu' }).click();
  await page.getByRole('button', { name: 'Hoàn tác' }).last().click();
  await expect(value(page, 'session')).toHaveValue('s-1');
  await expect(row(page, 'session').getByRole('checkbox', { name: /HttpOnly/ })).toBeChecked();
});

test('chuyển workspace thì không còn nút hoàn tác việc của workspace cũ', async ({
  openApp,
  bridge,
  server,
}) => {
  await bridge.call('workspace.create', { path: join(bridge.folder, 'khac'), name: 'Kho khác' });
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await page.getByRole('button', { name: 'Xóa theme' }).click();
  await expect(page.getByRole('button', { name: 'Hoàn tác' })).toBeVisible();
  const switcher = page.getByRole('button', { name: /^Đổi workspace, đang mở/ });
  await switcher.click();
  await page.getByRole('combobox', { name: 'Tìm workspace' }).fill('Kho khác');
  await page.keyboard.press('Enter');
  await expect(switcher).toHaveAccessibleName('Đổi workspace, đang mở Kho khác');
  await expect(page.getByRole('button', { name: 'Hoàn tác' })).toHaveCount(0);
});

test('dán, thêm, nhập và xuất cookie', async ({ openApp, bridge }) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await page.getByRole('button', { name: 'Thêm cookie' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('textbox', { name: 'Tên miền' }).fill('không phải tên miền');
  await dialog.getByRole('textbox', { name: 'Tên', exact: true }).fill('sid');
  await dialog.getByRole('button', { name: 'Thêm', exact: true }).click();
  await expect(dialog.getByRole('textbox', { name: 'Tên miền' })).toHaveAttribute('aria-invalid');
  await dialog.getByRole('textbox', { name: 'Tên miền' }).fill('api.cua-hang.test');
  await dialog.getByRole('button', { name: 'Thêm', exact: true }).click();
  await expect(page.getByRole('region', { name: 'api.cua-hang.test' })).toBeVisible();

  await page.getByRole('button', { name: 'Dán…' }).click();
  await dialog.getByRole('textbox', { name: /Header Cookie/ }).fill('a=1; b=hai');
  await dialog.getByRole('button', { name: 'Thêm', exact: true }).click();
  await expect(value(page, 'b')).toHaveValue('hai');

  const file = join(bridge.folder, 'cookies.txt');
  await page.getByRole('button', { name: 'Xuất…' }).click();
  await dialog.getByRole('textbox').fill(file);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Đã xuất 3 cookie')).toBeVisible();
  const text = await readFile(file, 'utf8');
  expect(text).toContain('api.cua-hang.test\tFALSE\t/\tFALSE\t0\tb\thai');

  await writeFile(file, `${text}\nhỏng\n.khac.test\tTRUE\t/\tTRUE\t0\tmoi\t1\n`);
  await page.getByRole('button', { name: 'Nhập…' }).click();
  await dialog.getByRole('textbox').fill(file);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Đã thêm 4 cookie')).toBeVisible();
  await expect(page.getByText(/Bỏ qua 1 dòng/)).toBeVisible();
  await page.getByRole('searchbox', { name: 'Tìm tên miền, tên cookie' }).fill('MOI');
  await expect(page.getByRole('listbox', { name: 'Tên miền' }).getByRole('option')).toHaveCount(1);
});

test('từ response tới đúng tên miền trong kho', async ({ openApp, server }) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await sendNew(page, `${server.url}/login`);
  await page
    .getByRole('tab', { name: /^Cookies?/ })
    .filter({ visible: true })
    .last()
    .click();
  await page.getByRole('button', { name: 'Mở kho cookie của 127.0.0.1' }).click();
  await expect(value(page, 'session')).toHaveValue('s-1');
});
