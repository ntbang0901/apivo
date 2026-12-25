import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankBody, blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const asText = (page: Page, table: string) =>
  page.getByRole('textbox', { name: `${table} dưới dạng chữ` });

test('sửa param dưới dạng chữ: thêm dòng và tắt dòng mà không mất chữ nào', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();

  await page.getByRole('button', { name: 'Sửa dưới dạng chữ' }).click();
  await asText(page, 'Params').click();
  await page.keyboard.press('Meta+ArrowDown');
  await page.keyboard.type('\ncolor:red\n// off: 12\n');

  await page.getByRole('button', { name: 'Sửa theo từng dòng' }).click();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toHaveText(
    '{{host}}/books?page={{page}}&size=20&color=red',
  );
  await expect(page.getByRole('combobox', { name: 'Tên, dòng 5' })).toHaveText('off');
});

test('form-data có cả chữ lẫn file soạn được dưới dạng chữ rồi gửi đúng', async ({
  openApp,
  workspace,
  server,
}) => {
  await writeFile(join(workspace.path, 'bia.txt'), 'ruột file');
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Thử') });
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Gửi bìa',
        method: 'POST',
        url: `${server.url}/echo`,
        body: { ...blankBody(), type: 'multipart' },
      }),
    },
    { parent },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Thử/ }).click();
  await page.getByRole('treeitem', { name: /Gửi bìa/ }).dblclick();
  await page.getByRole('tab', { name: /Body/ }).first().click();
  await page.getByRole('button', { name: 'Sửa dưới dạng chữ' }).click();
  await asText(page, 'form-data').click();
  await page.keyboard.type('title: Số đỏ\ncover: @bia.txt\nhandle: \\@an');
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();

  const { body } = server.received.at(-1) ?? { body: '' };
  expect(body).toContain('name="title"\r\n\r\nSố đỏ\r\n');
  expect(body).toMatch(/name="cover"; filename="bia\.txt"[\s\S]*\r\n\r\nruột file\r\n/);
  expect(body).toContain('name="handle"\r\n\r\n@an\r\n');
});
