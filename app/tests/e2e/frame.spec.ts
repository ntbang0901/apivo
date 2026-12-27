import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const boxOf = async (target: Locator) => {
  const box = await target.boundingBox();
  if (!box) throw new Error(`không thấy ${target}`);
  return box;
};
const middle = async (target: Locator) => {
  const { x, width } = await boxOf(target);
  return x + width / 2;
};
const sidebar = (page: Page) => page.getByTestId('sidebar');
const rail = (page: Page) => page.getByRole('navigation', { name: 'Các mục chính' });

async function set({ call }: TestWorkspace, more: object) {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, ...more } });
}

test('phím ở chỗ khác thì dòng đang chọn trong cây nhạt hơn dòng của tab đang mở', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  for (const name of ['Một', 'Hai']) {
    await workspace.add(
      { kind: 'request', ...blankRequest({ name, url: `/${name}` }) },
      { parent: collection },
    );
  }
  await set(workspace, { previewTabs: false });
  const page = await openApp();
  const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(name) });
  const ground = (name: string) =>
    row(name).evaluate((element) => getComputedStyle(element).backgroundColor);
  await row('Kho').click();
  await row('Một').click();
  await row('Hai').click();
  await page.getByRole('tab', { name: /Một/ }).click();
  await page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }).click();
  await expect(row('Hai')).toHaveAttribute('aria-selected', 'true');
  expect(await ground('Hai')).not.toBe(await ground('Một'));
  await page.getByRole('tree').focus();
  await expect.poll(async () => (await ground('Hai')) === (await ground('Một'))).toBe(true);
});
