import { expect, test } from './app';
import { selfSigned, startSelfSigned } from './secure';

test('mục Mạng cho biết chứng chỉ client nào đã gửi và nó có gì đáng ngờ', async ({
  openApp,
  bridge,
  workspace,
}) => {
  const secure = await startSelfSigned(bridge.folder, { asksClient: true });
  const own = selfSigned(bridge.folder, 'may-toi', 'May cua toi', 5);
  const certificate = { id: '1', host: secure.url, cert: own.cert, key: own.key, enabled: true };
  const change = { certificates: [certificate] };
  await workspace.call('settings.change', { change });
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();
  await page.keyboard.insertText(secure.url);
  await page.keyboard.press('Meta+Enter');
  const trust = 'Bỏ kiểm tra chứng chỉ cho request này rồi gửi lại';
  await page.getByRole('button', { name: trust }).click();
  await expect(page.getByText('200 OK')).toBeVisible();

  await page.getByRole('tab', { name: 'Mạng' }).click();
  await expect(page.getByText('Chứng chỉ client đã gửi')).toBeVisible();
  await expect(page.getByText('CN=May cua toi').first()).toBeVisible();
  await expect(page.getByText(/Sắp hết hạn/).first()).toBeVisible();

  // Console kể cùng chuyện đó, và không ở đâu có khóa riêng.
  await page.getByRole('button', { name: /^Console/ }).click();
  const log = page.getByRole('log', { name: 'Console' });
  await log.getByText('GET').last().click();
  await expect(log).toContainText('CN=May cua toi');
  await expect(page.locator('body')).not.toContainText('PRIVATE KEY');
  secure.stop();
});
