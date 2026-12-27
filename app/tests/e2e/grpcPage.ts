import type { Page } from '@playwright/test';
import { blankGrpc } from '../../src/features/grpc/blank';
import { blankCollection } from '../../src/state/blank';
import { expect, type TestWorkspace } from './app';

export const methodBox = (page: Page) =>
  page.getByRole('button', { name: /^Method gRPC/ }).filter({ visible: true });
export const tab = (page: Page, name: RegExp) =>
  page.getByRole('tab', { name }).filter({ visible: true });
export const code = (page: Page, text: string) =>
  expect(page.getByText(text, { exact: true }).filter({ visible: true }).first()).toBeVisible();

/** Tạo collection có một request gRPC, mở app rồi mở request đó. */
export async function openSaved(
  { workspace, openApp }: { workspace: TestWorkspace; openApp: () => Promise<Page> },
  change: Parameters<typeof blankGrpc>[0] & { name: string },
): Promise<Page> {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  await workspace.add(blankGrpc(change), { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: new RegExp(change.name) }).dblclick();
  await expect(methodBox(page)).toBeVisible();
  return page;
}

export async function chooseMethod(page: Page, name: string): Promise<void> {
  await methodBox(page).click();
  await page.getByRole('option', { name: new RegExp(`^${name}`) }).click();
}

/** Gõ đường dẫn vào hộp thoại thay cho hộp chọn file của máy. */
export async function pickPath(page: Page, path: string): Promise<void> {
  const field = page.getByRole('textbox', { name: 'Đường dẫn đầy đủ' });
  await expect(field).toBeFocused();
  await field.fill(path);
  await page.keyboard.press('Enter');
}
