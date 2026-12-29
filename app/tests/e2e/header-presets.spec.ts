import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('save three headers as a preset, insert into another request, and it sends right', async ({
  openApp,
  server,
  workspace,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Bán lẻ') });
  const request = (name: string, headers: [string, string][]) => {
    const rows = headers.map(([name, value]) => blankField({ name, value }));
    const doc = blankRequest({ name, url: `${server.url}/echo`, headers: rows });
    return workspace.add({ kind: 'request', ...doc }, { parent });
  };
  const kenh = { scope: 'globals', name: 'kenh', value: 'web bán lẻ', secret: false };
  await workspace.call('variables.set', kenh);
  await request('Đăng nhập', [
    ['X-Kenh', '{{kenh}}'],
    ['X-Cua-Hang', 'sach-cu'],
    ['Accept-Language', 'vi'],
  ]);
  await request('Lấy đơn', [['accept-language', 'en']]);
  const page = await openApp();
  const tree = page.getByRole('tree');
  const table = () => page.getByRole('tabpanel').filter({ visible: true });

  await tree.getByText('Bán lẻ').click();
  await page.keyboard.press('ArrowRight');
  await tree.getByText('Đăng nhập').click();
  await page.getByRole('tab', { name: /^Headers/ }).click();
  await table().getByRole('button', { name: 'Save as preset…' }).click();
  const saving = page.getByRole('dialog', { name: 'Save header preset' });
  await saving.getByRole('textbox', { name: 'Preset name' }).fill('Kênh web');
  await saving.getByRole('button', { name: 'Save preset' }).click();
  await expect(saving).toBeHidden();
  const manifest = () => readFileSync(join(workspace.path, 's1post.yaml'), 'utf8');
  await expect.poll(manifest).toContain('Kênh web');

  await tree.getByText('Lấy đơn').click();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .click();
  await table().getByRole('button', { name: 'Insert preset…' }).click();
  await page.getByRole('button', { name: 'Insert preset Kênh web' }).click();
  await expect(page.getByText('changed Accept-Language')).toBeVisible();
  await page.getByRole('combobox', { name: 'URL' }).filter({ visible: true }).focus();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  const sent = server.received.at(-1)?.headers;
  expect(sent?.['accept-language']).toBe('vi');
  expect(sent?.['x-cua-hang']).toBe('sach-cu');
  // The variable's value travels on the wire, while the preset keeps the variable name.
  expect(Buffer.from(String(sent?.['x-kenh']), 'latin1').toString()).toBe('web bán lẻ');
  expect(manifest()).toContain('{{kenh}}');
});
