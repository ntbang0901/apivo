import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { test as base, expect } from './app';
import { type AwsPortal, startAwsPortal, writeProfiles } from './awsPortal';

const test = base.extend<{ portal: AwsPortal }>({
  portal: async ({ bridge }, use) => {
    const portal = await startAwsPortal();
    await writeProfiles(bridge.folder, portal);
    await use(portal);
    await portal.stop();
  },
});

test('chọn profile AWS SSO, đăng nhập ngay chỗ báo lỗi rồi request được ký bằng khóa tạm', async ({
  openApp,
  workspace,
  bridge,
  portal,
}) => {
  const request = blankRequest({ name: 'Danh sách kho', url: `${portal.url}/kho` });
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  const visible = { visible: true };
  const button = (name: string) => page.getByRole('button', { name, exact: true }).filter(visible);
  const field = (name: string) => page.getByRole('combobox', { name, exact: true }).filter(visible);
  await page.getByRole('treeitem', { name: 'Kho', exact: true }).first().click();
  await page.getByRole('treeitem', { name: 'Danh sách kho' }).dblclick();
  await page.getByRole('tab', { name: 'Xác thực' }).filter(visible).click();
  await field('Kiểu xác thực').click();
  await page.getByRole('option', { name: 'AWS Signature' }).click();
  await field('Dịch vụ').fill('execute-api');
  await field('Lấy khóa từ').click();
  await page.getByRole('option', { name: /Profile trên máy này/ }).click();
  await expect(page.getByText(/Khóa ghi sẵn trong profile này/)).toBeVisible();
  await button('Chọn profile').click();
  await page.getByRole('menuitem', { name: /kho hàng/ }).click();
  await expect(field('Profile')).toHaveValue('kho hàng');
  await expect(page.getByText('Chưa đăng nhập AWS.')).toBeVisible();

  await button('Gửi').click();
  await button('Đăng nhập rồi gửi lại').click();
  const dialog = page.getByRole('dialog', { name: 'Nhập mã để đăng nhập' });
  await expect(dialog.getByRole('status', { name: 'Mã thiết bị' })).toHaveText('QKPL-ZXRT');
  portal.approve();
  await expect(page.getByText('200 OK', { exact: true }).filter(visible)).toBeVisible();
  const signature = String(portal.received.at(-1)?.headers.authorization);
  expect(signature).toContain('Credential=ASIACUATHU/');
  expect(signature).toContain('/ap-southeast-1/execute-api/');
  await expect(page.getByText('công ty', { exact: true }).filter(visible)).toBeVisible();

  await page.keyboard.press('Meta+s');
  await expect.poll(async () => (await everything(workspace.path)).includes('kho hàng')).toBe(true);
  const written = await everything(bridge.folder, 'nha');
  for (const secret of portal.issued) expect(written).not.toContain(secret);
});

/** Nội dung mọi file dưới `folder`, trừ thư mục con tên `skipped`. */
async function everything(folder: string, skipped?: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const own = entries.map((one) => (one.isFile() ? join(one.parentPath, one.name) : ''));
  const files = own.filter((path) => path && !(skipped && path.startsWith(join(folder, skipped))));
  // File tạm lúc app đang ghi có thể biến mất trước khi kịp đọc.
  const contents = await Promise.all(files.map((path) => readFile(path, 'latin1').catch(() => '')));
  return Buffer.from(contents.join('\n'), 'latin1').toString();
}
