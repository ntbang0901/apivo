import { expect, test } from './app';
import { fillSample } from './sample';

/** Bộ khóa mà bản trước ghi, nạp thẳng vào rồi mở app bằng bản này. */
test('người dùng cũ mở lên thấy đúng những gì đã xếp, và không khóa nào bị xóa', async ({
  openApp,
  workspace,
  server,
  page,
}) => {
  await fillSample(workspace, server.url);
  const app = {
    'size sidebar': 180,
    'size side-panel': 700,
    'size drawer': 200,
    'bar rail': {
      // Bản cũ ghi cả danh sách, gồm mọi mục nó có.
      order: ['mocks', 'environments', 'collections', 'datasets', 'git', 'history', 'search'],
      hidden: ['datasets', 'git'],
    },
    'bar panels': {
      order: ['info', 'variables', 'snippets', 'sends', 'changes'],
      hidden: ['snippets'],
    },
    'bar status': { order: [], hidden: ['cookies', 'console'] },
    'sides swapped': false,
  };
  const own = {
    sidebar: 'environments',
    'last sidebar': 'collections',
    sidePanel: 'variables',
    drawer: 'terminal',
    'tree filters': true,
  };
  for (const [key, value] of Object.entries(app)) {
    await workspace.call('state.set', { key, value, app: true });
  }
  for (const [key, value] of Object.entries(own)) {
    await workspace.call('state.set', { key, value });
  }
  await openApp();
  await expect(page.getByRole('treeitem', { name: /API cửa hàng/ })).toBeVisible();
  // Chưa bấm gì thì chưa ghi khóa mới.
  expect((await workspace.call('state.all')).workspace).not.toHaveProperty(['open sections']);
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();

  // Đang chọn Môi trường thì tab Mục sáng, mục đó mở cùng Collections.
  const rail = page.getByRole('navigation', { name: 'Main sections' });
  await expect(rail.getByRole('button', { name: 'Items', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  const sidebar = page.getByTestId('sidebar');
  const head = (name: string) => sidebar.getByRole('button', { name, exact: true });
  await expect(head('Collections')).toHaveAttribute('aria-expanded', 'true');
  await expect(head('Environments')).toHaveAttribute('aria-expanded', 'true');

  // Thứ tự và mục đã ẩn áp trong từng nhóm.
  const sections = await sidebar
    .locator('[data-section]')
    .evaluateAll((all) => all.map((one) => one.getAttribute('data-section')));
  expect(sections).toEqual(['mocks', 'environments', 'collections', 'runs', 'trash']);
  await expect(rail.getByRole('button', { name: 'Git' })).toHaveCount(0);
  await expect(rail.getByRole('button', { name: 'History' })).toBeVisible();

  const width = (id: string) =>
    page.locator(`#${id}`).evaluate((element) => (element as HTMLElement).offsetWidth);
  // Cỡ cũ nằm ngoài giới hạn mới thì kéo về trong giới hạn.
  await expect.poll(() => width('sidebar')).toBe(200);
  await expect.poll(() => width('side-panel')).toBe(520);
  await expect(page.locator('#drawer')).toBeVisible();

  await expect(page.locator('aside')).toHaveAttribute('aria-label', 'Variables');
  const icons = page.locator('aside [data-bar-item]');
  await expect
    .poll(() => icons.evaluateAll((all) => all.map((one) => one.getAttribute('data-bar-item'))))
    .toEqual(['info', 'variables', 'sends', 'changes']);

  // Ẩn Cookie từ bản cũ không làm mất menu Công cụ.
  const status = page.getByRole('contentinfo');
  await expect(status.getByRole('button', { name: 'Tools' })).toBeVisible();
  await expect(status.getByRole('button', { name: /Console/ })).toHaveCount(0);

  // Không khóa nào bị xóa.
  const kept = await workspace.call('state.all');
  for (const [key, value] of Object.entries(app)) expect(kept.app[key], key).toEqual(value);
  for (const key of Object.keys(own)) expect(kept.workspace, key).toHaveProperty([key]);

  await openApp();
  await expect.poll(() => width('sidebar')).toBe(200);
  await expect(head('Environments')).toHaveAttribute('aria-expanded', 'true');
});
