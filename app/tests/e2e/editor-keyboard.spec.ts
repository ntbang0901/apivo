import type { Page } from '@playwright/test';
import { blankBody, blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Nút vừa bấm biến mất ngay sau đó, nên con trỏ phải có chỗ mới thay vì rơi về thân trang. */
async function open(
  page: Page,
  workspace: TestWorkspace,
  request: Parameters<typeof blankRequest>[0],
) {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Try', ...request }) },
    { parent: shop },
  );
  return async () => {
    await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Try/ }).dblclick();
  };
}

const section = (page: Page, name: RegExp) =>
  page.getByRole('tablist', { name: 'Request sections' }).getByRole('tab', { name });

test('tắt rồi bật header tự thêm bằng phím cách: dòng đứng yên, còn tên, còn con trỏ', async ({
  openApp,
  workspace,
  page,
}) => {
  const show = await open(page, workspace, { url: 'https://a.test/x' });
  await openApp();
  await show();
  await section(page, /^Headers/).click();
  await page.getByRole('button', { name: /auto-generated/ }).click();
  const added = page.getByRole('region', { name: 'Added by the app when sending' });
  const names = () => added.getByText(/^(User-Agent|Accept|Host)$/).allTextContents();
  await expect.poll(names).toEqual(['User-Agent', 'Accept', 'Host']);

  await added.getByRole('checkbox', { name: 'Turn off User-Agent' }).focus();
  await page.keyboard.press('Space');
  const off = added.getByRole('checkbox', { name: 'Turn on User-Agent' });
  await expect(off).toBeFocused();
  await expect(section(page, /^Headers/)).toHaveText('Headers5');
  await expect(off).toBeFocused();
  expect(await names()).toEqual(['User-Agent', 'Accept', 'Host']);

  await page.keyboard.press('Space');
  await expect(section(page, /^Headers/)).toHaveText('Headers6');
  await expect(added.getByRole('checkbox', { name: 'Turn off User-Agent' })).toBeFocused();
});

test('sửa hộ, thay máy chủ, xóa dòng, chuyển sang raw JSON: con trỏ sang đúng chỗ kế tiếp', async ({
  openApp,
  workspace,
  page,
}) => {
  await workspace.call('variables.set', {
    scope: 'globals',
    name: 'shop',
    value: 'https://a.test',
    secret: false,
  });
  const show = await open(page, workspace, {
    method: 'POST',
    url: 'https://a.test/x',
    headers: [blankField({ name: 'Conten-Type', value: 'text/csv' }), blankField({ name: 'X-A' })],
    body: { ...blankBody(), type: 'form', form: [blankField({ name: '{\n  "a": 1,\n}' })] },
  });
  await openApp();
  await show();
  await section(page, /^Headers/).click();
  await page.getByRole('button', { name: 'Fix it' }).focus();
  await page.keyboard.press('Enter');
  const headers = page.getByRole('table', { name: 'Headers' });
  const name = headers.getByRole('combobox', { name: 'Name, row 1' });
  await expect(name).toBeFocused();
  await expect(name).toHaveValue('Content-Type');

  await headers.getByRole('button', { name: 'Delete Content-Type' }).focus();
  await page.keyboard.press('Enter');
  await expect(name).toBeFocused();
  await expect(name).toHaveValue('X-A');

  await page.getByRole('button', { name: 'Replace host with {{shop}}' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue('{{shop}}/x');
});

test('mở khung mã lúc chưa có địa chỉ rồi gõ địa chỉ thì con trỏ ở yên trong ô', async ({
  openApp,
  page,
}) => {
  await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.press('Meta+Alt+c');
  await expect(page.getByText('The request has no address yet')).toBeVisible();
  const address = page.getByRole('combobox', { name: 'URL' });
  await address.fill('https://a.test');
  await expect(page.getByRole('region', { name: 'Code for the request' })).toContainText('a.test');
  await expect(address).toBeFocused();
});

test('đổi giữa bảng và dạng chữ, bỏ lời nhắc, mở ô thay: con trỏ không rơi mất', async ({
  openApp,
  workspace,
  page,
}) => {
  const show = await open(page, workspace, {
    method: 'POST',
    url: 'https://a.test/x',
    body: { ...blankBody(), type: 'form', form: [blankField({ name: '{\n  "a": 1\n}' })] },
  });
  await openApp();
  await show();
  await section(page, /^Body/).click();
  await page.getByRole('button', { name: 'Bulk edit' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Key-value edit' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Bulk edit' })).toBeFocused();

  await page.getByRole('button', { name: "Don't suggest this for this request" }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('combobox', { name: 'Name, row 1' })).toBeFocused();

  await page.getByRole('radio', { name: 'raw' }).click();
  await page.getByRole('textbox', { name: 'Body content' }).click();
  const find = page.getByRole('textbox', { name: 'Find', exact: true });
  await page.keyboard.press('Meta+Alt+f');
  await expect(find).toBeFocused();
  await page.keyboard.type('a');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Alt+f');
  await expect(page.getByRole('textbox', { name: 'Replace with' })).toBeFocused();
  await page.keyboard.press('Meta+f');
  await expect(find).toBeFocused();

  // Khung soạn thấp thì hàng cuối của ô tìm vẫn cuộn tới được.
  await page.setViewportSize({ width: 1000, height: 560 });
  const last = page.getByRole('radio', { name: 'Everything' });
  await last.focus();
  await expect(last).toBeInViewport({ ratio: 1 });
});

test('đổi ngôn ngữ raw là một bước hoàn tác, còn cả sau khi sang mục khác', async ({
  openApp,
  workspace,
  page,
}) => {
  const show = await open(page, workspace, {
    method: 'POST',
    url: 'https://a.test/x',
    headers: [blankField({ name: 'Content-Type', value: 'application/json' })],
    body: { ...blankBody(), type: 'json', text: '' },
  });
  await openApp();
  await show();
  await section(page, /^Body/).click();
  const body = page.getByRole('textbox', { name: 'Body content' });
  const language = page.getByRole('combobox', { name: 'Raw language' });
  await expect(page.locator('.cm-placeholder')).toBeVisible();
  await body.click();
  await page.keyboard.type('1');
  await language.click();
  await page.getByRole('option', { name: 'XML' }).click();
  await expect(language).toHaveText('XML');
  await body.click();
  await page.keyboard.type('2');

  await section(page, /^Params/).click();
  await section(page, /^Body/).click();
  await body.click();
  await page.keyboard.press('Meta+z');
  await expect(body).toHaveText('1');
  await expect(language).toHaveText('XML');
  await page.keyboard.press('Meta+z');
  await expect(language).toHaveText('JSON');
  await expect(body).toHaveText('1');
  await page.keyboard.press('Meta+Shift+z');
  await expect(language).toHaveText('XML');
  await body.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.press('Delete');
  // Lời nhắc của JSON không được ở lại khi đã sang ngôn ngữ khác.
  await expect(page.locator('.cm-placeholder')).toHaveCount(0);
});
