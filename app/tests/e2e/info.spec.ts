import { execFileSync } from 'node:child_process';
import { expect, test } from './app';
import { fillSample } from './sample';

test('the info panel: where the file is, who edited it, what it inherits, and going there', async ({
  openApp,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=An', '-c', 'user.email=an@vidu.test', ...args], {
      cwd: workspace.path,
    });
  git('init', '-q');
  git('add', '.');
  git('commit', '-q', '-m', 'Dựng collection đầu tiên');

  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await page.keyboard.press('Meta+i');
  const panel = page.getByRole('complementary', { name: 'Info' });
  await expect(panel.getByText('Dựng collection đầu tiên')).toBeVisible();
  await expect(panel.getByRole('region', { name: 'File' })).toContainText('.yaml');

  await panel.getByRole('button', { name: /Authorization.*from API cửa hàng/ }).click();
  await expect(page.getByRole('tab', { name: 'Authorization' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await expect(page.getByRole('textbox', { name: 'Collection name' })).toHaveValue('API cửa hàng');

  await page.keyboard.press('Meta+i');
  await expect(panel).toHaveCount(0);
});
