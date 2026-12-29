import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { a11yProblems } from './a11yRules';
import { expect, openSection, type TestWorkspace, test } from './app';
import { type Bridge, startBridge } from './bridge';
import { startServer } from './server';

const VALUE = 'gia-tri/rat+bi mat=2026';
/** The forms a value could leak in. */
const FORMS = [
  VALUE,
  encodeURIComponent(VALUE),
  Buffer.from(VALUE).toString('base64'),
  Buffer.from(`:${VALUE}`).toString('base64'),
];

/** Which files in the folder still reveal the value. */
async function leaksIn(folder: string): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const files = entries.filter((entry) => entry.isFile());
  const leaks: string[] = [];
  for (const { parentPath, name } of files) {
    const content = await readFile(join(parentPath, name));
    if (FORMS.some((form) => content.includes(form))) leaks.push(join(parentPath, name));
  }
  return leaks;
}

const visible = (page: Page, role: 'combobox' | 'tab' | 'textbox', name: string | RegExp) =>
  page.getByRole(role, { name }).filter({ visible: true });
const status = (page: Page, text = '200 OK') =>
  page.getByText(text, { exact: true }).filter({ visible: true });
const send = (page: Page) =>
  page.getByRole('button', { name: 'Send', exact: true }).filter({ visible: true }).click();
const vaultButton = (page: Page) =>
  page.getByRole('contentinfo').getByRole('button', { name: 'Vault', exact: true });
const keep = (bridge: Bridge, name: string, domains: string[] = [], value = VALUE) =>
  bridge.call('vault.add', { name, value, domains });

/** Types the path into a dialog instead of the machine's file picker. */
async function pickPath(page: Page, path: string) {
  const field = page.getByRole('textbox', { name: 'Full path' });
  await expect(field).toBeFocused();
  await field.fill(path);
  await page.keyboard.press('Enter');
}

type RequestParts = Parameters<typeof blankRequest>[0];

async function addRequest(workspace: TestWorkspace, request: RequestParts) {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Thanh toán') });
  return workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Tạo đơn', ...request }) },
    { parent },
  );
}

async function openRequest(page: Page) {
  await page.getByRole('treeitem', { name: /Thanh toán/ }).click();
  await page.getByRole('treeitem', { name: /Tạo đơn/ }).dblclick();
  await expect(visible(page, 'textbox', 'Request name')).toHaveValue('Tạo đơn');
}

test('add an item and use it in a header: the server gets it right and the app reveals it nowhere', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await addRequest(workspace, { url: `${server.url}/echo` });
  const page = await openApp();
  await vaultButton(page).click();
  await page.getByRole('button', { name: 'Add to the vault' }).last().click();
  const dialog = page.getByRole('dialog', { name: 'Add to the vault' });
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await page.keyboard.type('Khóa thanh toán');
  await dialog.getByRole('textbox', { name: 'Value' }).fill(VALUE);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('table', { name: 'Vault items' })).toContainText('Khóa thanh toán');
  await expect(page.getByText(VALUE)).toHaveCount(0);

  await openRequest(page);
  await visible(page, 'tab', /^Headers/).click();
  await visible(page, 'combobox', 'Name, row 1').click();
  await page.keyboard.type('X-Khoa');
  await visible(page, 'combobox', 'Value, row 1').click();
  await page.keyboard.type('{{vault:kh');
  await expect(page.getByRole('option', { name: /Khóa thanh toán/ })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(visible(page, 'combobox', 'Value, row 1')).toHaveValue('{{vault:Khóa thanh toán}}');
  await send(page);
  await expect(status(page)).toBeVisible();
  const received = String(server.received.at(-1)?.headers['x-khoa']);
  expect(Buffer.from(received, 'latin1').toString()).toBe(VALUE);

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await log
    .getByText(/\/echo/)
    .first()
    .click();
  await expect(log.getByText(/X-Khoa/i).first()).toBeVisible();
  await expect(log).not.toContainText(VALUE);

  await page.keyboard.press('Meta+s');
  const sends = await workspace.call('history.list', {});
  expect(sends).toHaveLength(1);
  expect(JSON.stringify(sends)).not.toContain(VALUE);
  await vaultButton(page).click();
  await expect(page.getByRole('row', { name: /Khóa thanh toán/ })).not.toContainText('Never used');
  expect(await leaksIn(bridge.folder)).toEqual([]);
});

test('only sent to listed hosts, and a redirect to another host carries nothing', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const other = await startServer();
  try {
    const { host } = new URL(server.url);
    const { host: otherHost } = new URL(other.url);
    await keep(bridge, 'Khóa', [host], 'gia-tri-mot-may');
    await addRequest(workspace, {
      url: `${server.url}/go?to=${encodeURIComponent(`${other.url}/echo`)}`,
      headers: [blankField({ name: 'X-Khoa', value: '{{vault:Khóa}}' })],
    });
    const page = await openApp();
    await openRequest(page);
    await send(page);
    await expect(status(page)).toBeVisible();
    expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-mot-may');
    expect(other.received).toHaveLength(1);
    expect(JSON.stringify(other.received)).not.toContain('gia-tri-mot-may');

    await visible(page, 'combobox', 'URL').click();
    await page.keyboard.press('Meta+a');
    await page.keyboard.type(`${other.url}/echo`);
    await page.keyboard.press('Meta+Enter');
    const allow = page.getByRole('button', { name: `Allow ${otherHost} and send again` });
    await expect(allow).toBeVisible();
    await expect(
      page
        .getByText(/may not be sent to/)
        .filter({ visible: true })
        .first(),
    ).toBeVisible();
    expect(other.received).toHaveLength(1);
    await allow.click();
    await expect(status(page)).toBeVisible();
    expect(other.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-mot-may');
    const [item] = await bridge.call('vault.list');
    expect(item?.domains).toEqual([host, otherHost]);
  } finally {
    await other.stop();
  }
});

test('a script must ask to use the vault, and permission can be revoked', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await keep(bridge, 'Khóa ký', [], 'gia-tri-cho-script');
  await addRequest(workspace, {
    url: `${server.url}/echo`,
    scripts: {
      beforeRequest: '',
      afterResponse: [
        "pm.test('Lấy được khóa', async () => {",
        "  pm.expect(await pm.vault.get('Khóa ký')).to.eql('gia-tri-cho-script');",
        '});',
      ].join('\n'),
    },
  });
  const page = await openApp();
  await openRequest(page);
  const ask = page.getByRole('dialog', { name: 'Let a script use the vault?' });
  const tests = page
    .getByRole('tablist', { name: 'Response sections' })
    .getByRole('tab', { name: /^Test results/ })
    .filter({ visible: true });

  await send(page);
  await expect(ask).toContainText('read “Khóa ký”');
  await expect(ask).toContainText('Thanh toán');
  await ask.getByRole('button', { name: 'Deny' }).click();
  await expect(status(page)).toBeVisible();
  await tests.click();
  await expect(page.getByText(/not allowed to use/).first()).toBeVisible();

  await send(page);
  await ask.getByRole('button', { name: 'Always allow for this collection' }).click();
  await expect(tests).toContainText('1/1');
  await send(page);
  await expect(status(page)).toBeVisible();
  await expect(ask).toHaveCount(0);

  await vaultButton(page).click();
  await page.getByRole('radio', { name: 'Script access' }).click();
  await page.getByRole('button', { name: 'Revoke access for Thanh toán' }).click();
  await expect(page.getByText('No collections are always allowed yet.')).toBeVisible();
  await page.getByRole('tab', { name: /Tạo đơn/ }).click();
  await send(page);
  await ask.getByRole('button', { name: 'Allow this time' }).click();
  await expect(status(page)).toBeVisible();
});

test('set a password, lock the vault, send: asked the password then the request goes on', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await keep(bridge, 'Khóa', [], 'gia-tri-sau-khoa');
  await addRequest(workspace, {
    url: `${server.url}/books`,
    headers: [blankField({ name: 'X-Khoa', value: '{{vault:Khóa}}' })],
  });
  const page = await openApp();
  await vaultButton(page).click();
  await page.getByRole('button', { name: 'Password', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Set a password…' }).click();
  const setting = page.getByRole('dialog', { name: 'Set a vault password' });
  await expect(setting.getByLabel('New password', { exact: true })).toBeFocused();
  await setting.getByLabel('New password', { exact: true }).fill('mat khau dai');
  await setting.getByLabel('Type the new password again').fill('mat khau dai');
  await page.keyboard.press('Enter');

  const code = page.getByRole('dialog', { name: 'Vault recovery code' });
  const recovery = await code.getByRole('status', { name: 'Recovery code' }).innerText();
  await expect(code.getByRole('button', { name: 'Done' })).toBeDisabled();
  await code.getByRole('button', { name: 'Save to a file…' }).click();
  const saved = join(bridge.folder, 'ma.txt');
  await pickPath(page, saved);
  await expect(code.getByRole('button', { name: 'Done' })).toBeEnabled();
  expect(await readFile(saved, 'utf8')).toContain(recovery);
  await code.getByRole('button', { name: 'Done' }).click();

  await page.getByRole('contentinfo').getByRole('button', { name: 'Lock the vault now' }).click();
  await expect(page.getByText('The vault is locked', { exact: true })).toBeVisible();
  await openRequest(page);
  await send(page);
  const unlock = page.getByRole('dialog', { name: 'Unlock the vault' });
  await expect(unlock).toContainText('Khóa');
  expect(server.received).toHaveLength(0);
  await expect(unlock.getByLabel('Vault password')).toBeFocused();
  await page.keyboard.type('mat khau sai');
  await page.keyboard.press('Enter');
  await expect(unlock.getByLabel('Vault password')).toHaveAttribute('aria-invalid', 'true');
  await unlock.getByLabel('Vault password').fill('mat khau dai');
  await page.keyboard.press('Enter');
  await expect(status(page)).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-sau-khoa');
});

test('export the vault to an encrypted file and import it on another machine', async ({
  openApp,
  workspace: _,
  bridge,
}) => {
  await keep(bridge, 'Khóa', ['api.example.com']);
  await keep(bridge, 'Mật khẩu cũ');
  const page = await openApp();
  await vaultButton(page).click();
  await page.getByRole('button', { name: 'Export…' }).click();
  const exporting = page.getByRole('dialog', { name: 'Export the vault' });
  await exporting.getByLabel('File password').fill('mang sang may khac');
  await exporting.getByLabel('Type the password again').fill('mang sang may khac');
  await page.keyboard.press('Enter');
  const path = join(bridge.folder, 'ket.json');
  await pickPath(page, path);
  await expect(page.getByText('Exported 2 items')).toBeVisible();
  expect(await leaksIn(bridge.folder)).toEqual([]);

  const other = await startBridge();
  try {
    await keep(other, 'Khóa', [], 'gia-tri-dang-co');
    const { id } = await other.call('workspace.create', {
      path: join(other.folder, 'may-khac'),
      name: 'Máy khác',
    });
    expect(id).toBeTruthy();
    await other.call('state.set', {
      key: 'lastWorkspace',
      value: join(other.folder, 'may-khac'),
      app: true,
    });
    await page.goto('about:blank');
    await page.goto(other.url);
    await vaultButton(page).click();
    await page.getByRole('button', { name: 'Import…' }).click();
    await pickPath(page, path);
    const opening = page.getByRole('dialog', { name: 'Open the vault file' });
    await opening.getByLabel('File password').fill('mang sang may khac');
    await page.keyboard.press('Enter');
    const preview = page.getByRole('dialog', { name: 'Import into the vault' });
    await expect(preview.getByRole('listitem')).toHaveCount(2);
    await expect(preview.getByRole('listitem').filter({ hasText: 'Same name' })).toHaveCount(1);
    await preview.getByRole('radio', { name: "Use the file's version" }).click();
    await preview.getByRole('button', { name: 'Import 2 items' }).click();
    await expect(page.getByText('Imported 2 items into the vault')).toBeVisible();
    await page.getByRole('button', { name: 'Show the value of Khóa' }).click();
    await expect(page.getByRole('row', { name: /Khóa/ })).toContainText(VALUE);
    expect(await leaksIn(other.folder)).toEqual([]);
  } finally {
    await other.stop();
  }
});

test('store the token being typed into the vault and add a missing item, right at the input', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await addRequest(workspace, {
    url: `${server.url}/books?ma={{vault:Mã còn thiếu}}`,
    auth: { type: 'bearer', token: 'token-go-tay' },
    headers: [blankField({ name: 'X-Khoa', value: 'Khoa abc-123-def' })],
  });
  const page = await openApp();
  await openRequest(page);

  await visible(page, 'tab', /^Authorization/).click();
  await page
    .getByRole('button', { name: 'Choose from the vault' })
    .filter({ visible: true })
    .click();
  await page.getByRole('menuitem', { name: 'Move the typed value to the vault…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add to the vault' });
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Token thanh toán');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole('button', { name: 'Show value' }).filter({ visible: true }).last().click();
  await expect(page.getByText('token-go-tay')).toBeVisible();

  await visible(page, 'tab', /^Headers/).click();
  const header = visible(page, 'combobox', 'Value, row 1');
  await header.click();
  await page.keyboard.press('End');
  for (let step = 0; step < 'abc-123-def'.length; step++) {
    await page.keyboard.press('Shift+ArrowLeft');
  }
  await page
    .getByRole('toolbar', { name: 'Selected text' })
    .getByRole('button', { name: 'Move to the vault…' })
    .click();
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Khóa đuôi');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(header).toHaveValue('Khoa {{vault:Khóa đuôi}}');

  await page
    .getByText('{{vault:Mã còn thiếu}}')
    .filter({ visible: true })
    .first()
    .hover({ force: true });
  const card = page.getByRole('dialog', { name: 'Variable vault:Mã còn thiếu' });
  await expect(card).toContainText('Not in the vault');
  await card.getByRole('textbox', { name: 'Value in the vault' }).fill('m-42');
  await card.getByRole('button', { name: 'Add to the vault' }).click();
  await send(page);
  await expect(status(page)).toBeVisible();
  const { path, headers } = server.received.at(-1) ?? { path: '', headers: {} };
  expect(path).toBe('/books?ma=m-42');
  expect(headers).toMatchObject({
    authorization: 'Bearer token-go-tay',
    'x-khoa': 'Khoa abc-123-def',
  });
  expect((await bridge.call('vault.list')).map(({ name }) => name).toSorted()).toEqual([
    'Khóa đuôi',
    'Mã còn thiếu',
    'Token thanh toán',
  ]);
});

test('store a literal from a script into the vault, and the value read from the response', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await addRequest(workspace, {
    url: `${server.url}/login`,
    scripts: {
      beforeRequest: '',
      afterResponse: "pm.variables.set('khoa', 'khoa-viet-trong-script');",
    },
  });
  const page = await openApp();
  await openRequest(page);
  const dialog = page.getByRole('dialog', { name: 'Add to the vault' });

  await visible(page, 'tab', /^Scripts/).click();
  await page.getByRole('tab', { name: 'Post-response' }).click();
  const script = page.getByRole('region', { name: 'Post-response' }).locator('.cm-content');
  await script.click();
  await page.keyboard.press('End');
  for (let step = 0; step < "');".length; step++) await page.keyboard.press('ArrowLeft');
  for (let step = 0; step < 'khoa-viet-trong-script'.length; step++) {
    await page.keyboard.press('Shift+ArrowLeft');
  }
  await script.getByText("'khoa-viet-trong-script'").click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to the vault…' }).click();
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Khóa script');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(script).toHaveText('pm.variables.set(\'khoa\', await pm.vault.get("Khóa script"));');

  await send(page);
  await page.getByRole('button', { name: 'Allow this time' }).click();
  await expect(status(page)).toBeVisible();
  const token = page
    .getByRole('region', { name: 'Response body' })
    .getByText('"abc123"')
    .filter({ visible: true });
  await token.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to the vault…' }).click();
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toHaveValue('token');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByText('Added “token” to the vault').first()).toBeVisible();
  const items = await bridge.call('vault.list');
  expect(items.map(({ name }) => name).toSorted()).toEqual(['Khóa script', 'token']);
});

test('selecting text in a field offers creating a variable and storing to the vault', async ({
  openApp,
  workspace,
  server,
}) => {
  await addRequest(workspace, {
    url: `${server.url}/echo`,
    headers: [blankField({ name: 'X-Khoa', value: 'Khoa abc-123-def' })],
  });
  const page = await openApp();
  await openRequest(page);
  await visible(page, 'tab', /^Headers/).click();
  const header = visible(page, 'combobox', 'Value, row 1');
  await header.click();
  await page.keyboard.press('End');
  for (let step = 0; step < 'abc-123-def'.length; step++) {
    await page.keyboard.press('Shift+ArrowLeft');
  }
  const bar = page.getByRole('toolbar', { name: 'Selected text' });
  await expect(bar.getByRole('button')).toHaveText(['Save to variable…', 'Move to the vault…']);
  await bar.getByRole('button', { name: 'Save to variable…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Save to variable' });
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('duôi');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(header).toHaveValue('Khoa {{duôi}}');
});

test('a vault variable inside an expression still opens its card to view and add the value', async ({
  openApp,
  workspace,
  server,
}) => {
  await addRequest(workspace, {
    url: `${server.url}/echo`,
    headers: [blankField({ name: 'X-Khoa', value: '{{vault:Khóa gói | base64}}' })],
  });
  const page = await openApp();
  await openRequest(page);
  await visible(page, 'tab', /^Headers/).click();
  await page
    .getByText('{{vault:Khóa gói | base64}}')
    .filter({ visible: true })
    .first()
    .hover({ force: true });
  const card = page.getByRole('dialog', { name: 'Variable vault:Khóa gói | base64' });
  await expect(card).toContainText('Then applies: base64');
  await expect(card).toContainText('Not in the vault');
  await card.getByRole('textbox', { name: 'Value in the vault' }).fill('mo-khoa');
  await card.getByRole('button', { name: 'Add to the vault' }).click();
  await send(page);
  await expect(status(page)).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(Buffer.from('mo-khoa').toString('base64'));
});

test('environment variables from the vault, and the console shows values only when told', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await keep(bridge, 'Khóa', [], 'gia-tri-qua-bien');
  await addRequest(workspace, {
    url: `${server.url}/books`,
    headers: [blankField({ name: 'X-Khoa', value: '{{khoa}}' })],
  });
  const variable = { name: 'khoa', value: 'cu', description: '', secret: false, enabled: true };
  await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Máy tôi'),
    variables: [variable],
  });
  const page = await openApp();
  await openSection(page, 'Environments');
  await page.getByRole('button', { name: 'Use Máy tôi' }).click();
  await page.getByRole('button', { name: 'Máy tôi', exact: true }).first().dblclick();
  const table = page.getByRole('table', { name: 'Variables' });
  await table.getByRole('row').nth(1).hover();
  await table.getByRole('button', { name: 'Choose from the vault' }).first().click();
  await page.getByRole('menuitem', { name: 'Khóa' }).click();
  await expect(table.getByRole('button', { name: 'From the vault: Khóa' })).toBeVisible();
  await page.keyboard.press('Meta+s');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();

  await openRequest(page);
  await send(page);
  await expect(status(page)).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-qua-bien');

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  const openLast = () =>
    log
      .getByText(/\/books/)
      .last()
      .click();
  await page.getByRole('button', { name: 'Show secret values' }).click();
  await openLast();
  await expect(log.getByText(/X-Khoa/i).first()).toBeVisible();
  await expect(log).not.toContainText('gia-tri-qua-bien');
  await page.getByRole('button', { name: 'Clear console' }).click();
  await send(page);
  await openLast();
  await expect(log).toContainText('gia-tri-qua-bien');
  await page.getByRole('button', { name: 'Hide them' }).click();
  await expect(log).not.toContainText('gia-tri-qua-bien');
});

for (const theme of ['light', 'dark'] as const) {
  test(`the vault page and its dialogs have names and enough contrast, ${theme}`, async ({
    openApp,
    workspace,
    bridge,
  }) => {
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, theme } });
    await keep(bridge, 'Khóa', ['api.example.com']);
    const { id } = await keep(bridge, 'Khóa cũ');
    await bridge.call('vault.change', { id, enabled: false });
    await bridge.call('vault.add', { name: 'Trống', note: 'Hỏi lại' });
    const page = await openApp();
    const found: Record<string, string[]> = {};
    const check = async (screen: string) => {
      await page.waitForTimeout(250);
      const problems = await a11yProblems(page);
      if (problems.length) found[screen] = problems;
    };
    await vaultButton(page).click();
    await check('các mục');
    await page.getByRole('checkbox', { name: 'Select Khóa', exact: true }).click();
    await check('đang chọn');
    await page.getByRole('button', { name: 'Khóa', exact: true }).click();
    await check('sửa mục');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Export…' }).click();
    await page.getByRole('radio', { name: 'Not encrypted' }).click();
    await check('xuất');
    await page.keyboard.press('Escape');
    await bridge.call('vault.setPassword', { password: 'mat khau dai' });
    await bridge.call('vault.lock');
    await page.getByRole('button', { name: 'Unlock', exact: true }).click();
    await check('mở khóa');
    await page.keyboard.press('Escape');
    await page.getByRole('radio', { name: 'Script access' }).click();
    await check('quyền của script');
    expect(found).toEqual({});
  });
}
