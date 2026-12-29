import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const SHARED = `tien = {
  /**
   * Cộng phí vào giá.
   * @param {number} gia giá gốc
   * @param {number} phi phí giao hàng
   * @returns {number} giá phải trả
   */
  cong(gia, phi) {
    return gia + phi;
  },
};`;

test('functions declared on a collection are suggested, documented while typing arguments and on hover, and really callable', async ({
  openApp,
  server,
  workspace,
}) => {
  const shop = await workspace.add({
    kind: 'collection',
    ...blankCollection('Cửa hàng'),
    scripts: { beforeRequest: SHARED, afterResponse: '' },
  });
  const request = blankRequest({ name: 'Tính tiền', url: `${server.url}/echo` });
  await workspace.add({ kind: 'request', ...request }, { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Tính tiền/ }).dblclick();
  await page.getByRole('tab', { name: 'Scripts' }).click();
  await page.getByRole('tab', { name: 'Post-response' }).click();

  const code = page.getByRole('textbox', { name: 'Post-response' });
  await code.click();
  await page.keyboard.type("pm.test('tổng', () => pm.expect(tien.");
  await expect(page.getByRole('option', { name: /cong/ })).toBeVisible();
  await expect(page.locator('.cm-completionInfo')).toContainText('Cộng phí vào giá.');
  // Having text in the page is not enough: the pane was once squeezed into a tiny square.
  const shown = await page.locator('.cm-completionInfo').boundingBox();
  expect(shown?.width).toBeGreaterThan(150);
  await page.getByRole('option', { name: /cong/ }).click();
  await page.keyboard.type('(1, ');
  const hint = page.locator('.cm-tooltip').filter({ hasText: 'phí giao hàng' });
  await expect(hint).toBeVisible();
  await expect(hint).not.toContainText('giá gốc');
  await page.keyboard.type('2)).to.eql(3));');
  await expect(hint).toHaveCount(0);

  await code.getByText('cong', { exact: true }).hover();
  const about = page.locator('.cm-tooltip').filter({ hasText: 'Declared in Cửa hàng' });
  await expect(about).toContainText('giá phải trả');

  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('tab', { name: 'Test results 1/1' })).toBeVisible();
});
