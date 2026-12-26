import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

test('biến bí mật dùng được khi gửi nhưng không nằm trong file nào của workspace', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('navigation').getByRole('button', { name: 'Môi trường' }).click();
  await page.getByRole('button', { name: 'Dùng Máy tôi' }).click();
  await page.getByRole('button', { name: 'Máy tôi', exact: true }).first().dblclick();

  const table = page.getByRole('table', { name: 'Biến' });
  await table.getByRole('combobox', { name: 'Tên, dòng 3' }).click();
  await page.keyboard.type('khoa');
  await table.getByRole('button', { name: 'Giữ bí mật, không ghi vào file' }).nth(1).click();
  await table.getByRole('textbox', { name: 'Giá trị bí mật, dòng 3' }).click();
  await page.keyboard.type('gia-tri-rieng');
  await page.keyboard.press('Meta+s');
  await expect(page.getByRole('button', { name: 'Lưu', exact: true })).toBeDisabled();

  await page.getByRole('navigation').getByRole('button', { name: 'Collections' }).click();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .first()
    .click();
  await page.getByRole('combobox', { name: 'Tên, dòng 1' }).filter({ visible: true }).click();
  await page.keyboard.type('X-Khoa');
  await page.getByRole('combobox', { name: 'Giá trị, dòng 1' }).filter({ visible: true }).click();
  await page.keyboard.type('{{khoa}}');
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-rieng');

  const files = (await readdir(workspace.path, { recursive: true })).filter((name) =>
    name.endsWith('.yaml'),
  );
  const texts = await Promise.all(
    files.map((name) => readFile(join(workspace.path, name), 'utf8')),
  );
  expect(texts.join('\n')).toContain('khoa');
  expect(texts.join('\n')).not.toContain('gia-tri-rieng');
});

test('chuyển sang collection có môi trường riêng thì tự đổi, và quay lại được', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local, production } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const other = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kho vận 🚚'),
    environments: [production],
  });
  for (const name of ['Tạo vận đơn', 'Hủy vận đơn']) {
    await workspace.add(
      { kind: 'request', ...blankRequest({ name, url: server.url }) },
      { parent: other },
    );
  }
  const page = await openApp();
  const picker = page.getByRole('button', { name: /^Môi trường: / });
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(picker).toHaveText('Máy tôi');

  await page.getByRole('treeitem', { name: /Kho vận/ }).click();
  await page.getByRole('treeitem', { name: /Tạo vận đơn/ }).dblclick();
  await expect(page.getByText('Đã chuyển sang môi trường Production')).toBeVisible();
  await expect(picker).toHaveText('Production');
  await page.getByRole('button', { name: 'Quay lại' }).click();
  await expect(picker).toHaveText('Máy tôi');

  await page.getByRole('treeitem', { name: /Hủy vận đơn/ }).dblclick();
  await expect(page.getByRole('tab', { name: /Hủy vận đơn/ })).toBeVisible();
  await expect(picker).toHaveText('Máy tôi');
});

test('bộ chọn môi trường: tìm, ghim vào collection đang mở, đặt mặc định, xem thứ tự đè', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection, production, local } = await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).dblclick();
  await page.keyboard.press('Meta+e');
  const picker = page.getByRole('dialog', { name: 'Chọn môi trường' });
  await expect(picker.getByRole('searchbox', { name: 'Tìm môi trường' })).toBeFocused();
  await page.keyboard.type('prod');
  await expect(picker.getByRole('button', { name: 'Máy tôi', exact: true })).toBeHidden();
  await page.keyboard.press('Enter');
  await expect(picker).toBeHidden();
  await expect(page.getByRole('button', { name: 'Môi trường: Production' })).toBeVisible();

  const pin = async (name: string) => {
    await page.keyboard.press('Meta+e');
    await picker.getByRole('button', { name: `Việc khác với ${name}` }).click();
    await page.getByRole('menuitem', { name: 'Ghim vào API cửa hàng' }).click();
  };
  await pin('Production');
  await expect(picker.getByRole('region', { name: 'Ghim vào API cửa hàng' })).toBeVisible();
  await expect(
    picker.getByText('Production › Máy tôi › API cửa hàng › Biến toàn cục'),
  ).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(picker).toBeHidden();
  await pin('Máy tôi');
  await page.keyboard.press('Escape');
  const pinned = page.getByRole('list', { name: 'Môi trường nên dùng' });
  await pinned.getByRole('button', { name: 'Đặt Máy tôi làm mặc định' }).click();
  const read = async () => (await workspace.call('item.read', { id: collection })).doc;
  await expect.poll(read).toMatchObject({ environments: [local, production] });
});

test('so sánh môi trường: thấy biến thiếu, điền ngay trong bảng, bí mật không vào file', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  const staging = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Staging'),
  });
  const page = await openApp();
  await page.keyboard.press('Meta+e');
  await page.getByRole('button', { name: 'So sánh các môi trường' }).click();
  await page.getByRole('checkbox', { name: 'Chỉ biến còn thiếu (2)' }).click();
  await page.getByRole('textbox', { name: 'price trong Staging' }).fill('120000');
  await page.getByRole('textbox', { name: 'token trong Staging' }).fill('bi-mat-2');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Không có biến nào như vậy.')).toBeVisible();
  const read = async (id: string) => (await workspace.call('item.read', { id })).doc;
  await expect
    .poll(() => read(staging))
    .toMatchObject({
      variables: [
        { name: 'price', value: '120000', secret: false },
        { name: 'token', value: null, secret: true },
      ],
    });
  expect(await workspace.call('variables.reveal', { scope: staging, name: 'token' })).toBe(
    'bi-mat-2',
  );
  await page.getByRole('checkbox', { name: 'Chỉ biến còn thiếu' }).click();
  await page.getByRole('textbox', { name: 'price trong Máy tôi' }).fill('1');
  await page.keyboard.press('Tab');
  await expect.poll(() => read(local)).toMatchObject({ variables: [{ value: '1' }, {}] });
});
