import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const sidebar = (page: Page) => page.getByTestId('sidebar');
const head = (page: Page, name: string) => sidebar(page).getByRole('button', { name, exact: true });
const roots = (page: Page) => page.locator('[role="treeitem"][aria-level="1"]');

async function collections({ add }: TestWorkspace) {
  for (const name of ['Đơn hàng', 'Kho', 'Vận chuyển']) {
    await add({ kind: 'collection', ...blankCollection(name) });
  }
}

test('ghim collection bằng ngôi sao: đứng đầu cả khi mở lại app, bỏ ghim thì về chỗ cũ', async ({
  openApp,
  workspace,
}) => {
  await collections(workspace);
  let page = await openApp();
  const names = () => roots(page).locator('[class*=name]').allInnerTexts();
  await roots(page).filter({ hasText: 'Vận chuyển' }).hover();
  await page.getByRole('button', { name: 'Đánh dấu sao cho Vận chuyển' }).click();
  await expect.poll(names).toEqual(['Vận chuyển', 'Đơn hàng', 'Kho']);
  // Bấm sao không mở hay gập collection.
  await expect(roots(page).filter({ hasText: 'Vận chuyển' })).toHaveAttribute(
    'aria-expanded',
    'false',
  );

  page = await openApp();
  await expect.poll(names).toEqual(['Vận chuyển', 'Đơn hàng', 'Kho']);
  // Đang lọc mà ghim thì dòng không mất.
  const filter = page.getByRole('searchbox', { name: 'Lọc theo tên, URL, method, nhãn' });
  await filter.fill('kho');
  await roots(page).first().hover();
  await page.getByRole('button', { name: 'Đánh dấu sao cho Kho' }).click();
  await expect(roots(page).filter({ hasText: 'Kho' })).toBeVisible();
  await filter.fill('');
  await roots(page).filter({ hasText: 'Kho' }).getByRole('button', { name: 'Có sao' }).click();
  await roots(page)
    .filter({ hasText: 'Vận chuyển' })
    .getByRole('button', { name: 'Có sao' })
    .click();
  await expect.poll(names).toEqual(['Đơn hàng', 'Kho', 'Vận chuyển']);
});

test('mục gập mở được cùng lúc, nhớ qua lần mở sau, và đang lọc thì ghi số dòng khớp', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  let page = await openApp();
  await expect(head(page, 'Môi trường')).toHaveAttribute('aria-expanded', 'false');
  await openSection(page, 'Môi trường');
  await expect(sidebar(page).getByRole('button', { name: 'Dùng Production' })).toBeVisible();
  await expect(page.getByRole('tree')).toBeVisible();
  const line = page.getByRole('separator', { name: 'Chiều cao mục thanh bên' });
  await expect(line).toHaveAttribute('aria-valuenow', '50');

  page = await openApp();
  await expect(head(page, 'Môi trường')).toHaveAttribute('aria-expanded', 'true');
  // Bàn phím: trái là gập, phải là mở, xuống là vào danh sách.
  await head(page, 'Môi trường').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(head(page, 'Môi trường')).toHaveAttribute('aria-expanded', 'false');
  await page.getByRole('searchbox', { name: 'Lọc theo tên, URL, method, nhãn' }).fill('pro');
  await expect(sidebar(page).locator('[data-section="environments"] header')).toContainText('1');
  await head(page, 'Collections').focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('tree')).toBeFocused();
});

test('mục Thùng rác và Các lần chạy đi thẳng tới trang của chúng', async ({ openApp }) => {
  const page = await openApp();
  await head(page, 'Thùng rác').click();
  await expect(page.getByRole('tab', { name: 'Thùng rác' })).toBeVisible();
  await head(page, 'Các lần chạy').click();
  await expect(page.getByRole('tab', { name: 'Các lần chạy' })).toBeVisible();
});

test('tab của request chưa đặt tên ghi phần cuối địa chỉ, rê hay Tab tới thì thấy đủ', async ({
  openApp,
}) => {
  const page = await openApp();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  const tabs = page.getByRole('tablist').first().getByRole('tab');
  for (const path of ['/orders/12', '/books/12']) {
    await page.keyboard.press('Meta+t');
    await address.fill(`https://a.example${path}`);
  }
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'books/12']);
  // Tên đọc lên vẫn đủ đường dẫn.
  await expect(page.getByRole('tab', { name: /\/orders\/12/ })).toBeVisible();

  await address.fill('https://a.example/books/add');
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'add']);
  await address.fill('https://a.example');
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'a.example']);

  await tabs.first().hover();
  await expect(page.getByText('GET https://a.example/orders/12')).toBeVisible();
  await tabs.last().focus();
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByText('GET https://a.example/orders/12')).toBeVisible();
});

test('request đã đặt tên thì tab giữ tên', async ({ openApp, workspace }) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Tồn kho', url: '/stock/all' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Tồn kho/ }).click();
  await expect(page.getByRole('tablist').first().getByRole('tab')).toHaveText([/Tồn kho/]);
  await expect(page.locator('[data-tab] [data-tail]')).toHaveCount(0);
});

test('khung Biến: biến thiếu đứng đầu, sửa ngay trên dòng, Esc trả lại giá trị cũ', async ({
  openApp,
  workspace,
  server,
}) => {
  const variable = (name: string, value: string) => ({
    name,
    value,
    description: '',
    secret: false,
    enabled: true,
  });
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Giỏ'),
    variables: [variable('cartUrl', server.url), variable('coupon', ''), variable('unused', 'x')],
  });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Thêm', url: '{{cartUrl}}/add?c={{coupon}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Giỏ/ }).click();
  await page.getByRole('treeitem', { name: /Thêm/ }).click();
  await page.getByRole('button', { name: 'Biến của request' }).click();
  const used = page.getByRole('region', { name: 'Request này dùng' });
  await expect(used.getByRole('button')).toHaveText([/coupon/, /cartUrl/]);
  await expect(used.getByText('1 cần giá trị')).toBeVisible();

  await used.getByRole('button', { name: /coupon/ }).click();
  const input = page.getByRole('textbox', { name: 'Giá trị của coupon' });
  await input.fill('bỏ');
  await input.press('Escape');
  await expect(used.getByText('1 cần giá trị')).toBeVisible();

  await used.getByRole('button', { name: /coupon/ }).click();
  await input.pressSequentially('GIAM10');
  await input.press('Enter');
  await expect(used.getByText('1 cần giá trị')).toHaveCount(0);
  await expect(used.locator('[data-lacking]')).toHaveCount(0);
  // Nhóm bên dưới đổi theo ngay.
  await expect(
    page.getByRole('region', { name: 'Giỏ' }).getByRole('button', { name: /coupon/ }),
  ).toContainText('GIAM10');

  await page.getByRole('searchbox', { name: 'Tìm biến' }).fill('unu');
  await expect(used).toHaveCount(0);
});

test('khung Biến: giá trị nhiều dòng sửa xong vẫn đủ các dòng, Enter lưu còn ⇧Enter xuống dòng', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kho'),
    variables: [
      { name: 'note', value: 'một\nhai\nba', description: '', secret: false, enabled: true },
    ],
  });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Gửi', url: '/x?note={{note}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Gửi/ }).click();
  await page.getByRole('button', { name: 'Biến của request' }).click();
  const used = page.getByRole('region', { name: 'Request này dùng' });
  const input = page.getByRole('textbox', { name: 'Giá trị của note' });
  const edit = async (keys: string[], after: string) => {
    await used.getByRole('button', { name: /note/ }).click();
    for (const key of keys) await page.keyboard.press(key);
    await expect(input).toHaveValue(after);
    await page.keyboard.press('Enter');
    await expect(input).toHaveCount(0);
  };
  await edit(['Meta+ArrowDown', 'x'], 'một\nhai\nbax');
  await edit(['Meta+ArrowDown', 'Shift+Enter', 'y'], 'một\nhai\nbax\ny');
  await expect
    .poll(async () => {
      const variables = await workspace.call('variables.visible', { item: collection });
      return variables.find(({ name }) => name === 'note')?.value;
    })
    .toBe('một\nhai\nbax\ny');
});

test('khung Biến: số biến cần giá trị đếm cả mục trong két chưa có', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Gửi', url: '/x?a={{vault:Chưa có}}&b={{la}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Gửi/ }).click();
  await page.getByRole('button', { name: 'Biến của request' }).click();
  const used = page.getByRole('region', { name: 'Request này dùng' });
  await expect(used.locator('[data-lacking]')).toHaveCount(2);
  await expect(used.getByText('2 cần giá trị')).toBeVisible();
  // Chưa có biến toàn cục nào thì vẫn thấy chỗ của chúng và cách thêm.
  await expect(page.getByRole('region', { name: 'Biến toàn cục' })).toBeVisible();
});

test('khung Biến hẹp nhất, chữ tiếng Anh: tên khung vẫn đủ chữ', async ({
  openApp,
  workspace,
  page,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, language: 'en' } });
  await page.setViewportSize({ width: 880, height: 640 });
  await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('button', { name: 'Request variables' }).click();
  await expect(page.locator('#side-panel')).toHaveCSS('width', '240px');
  const title = page.locator('aside').getByRole('heading', { name: 'Request variables' });
  const [needs, has] = await title.evaluate((h2) => [h2.scrollWidth, h2.clientWidth]);
  expect(needs).toBeLessThanOrEqual(has ?? 0);
});
