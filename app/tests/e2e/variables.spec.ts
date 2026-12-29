import type { Page } from '@playwright/test';
import { blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { expect, openSection, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const send = (page: Page) => page.getByRole('button', { name: 'Send', exact: true });

async function openRequest(page: Page, name: RegExp): Promise<void> {
  const collection = page.getByRole('treeitem', { name: /API cửa hàng/ });
  if ((await collection.getAttribute('aria-expanded')) !== 'true') await collection.click();
  const folder = page.getByRole('treeitem', { name: /^Sách/ });
  if ((await folder.getAttribute('aria-expanded')) !== 'true') await folder.click();
  await page.getByRole('treeitem', { name }).dblclick();
}

test('type a trial value for an undeclared variable, send, then add it to the environment', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('?don={{mã đơn}}');
  await page.keyboard.press('Escape');

  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Alt+Enter');
  const card = page.getByRole('dialog', { name: 'Variable mã đơn' });
  await expect(card.getByText('No such variable yet')).toBeVisible();
  await expect(card.getByRole('textbox', { name: 'Temporary value' })).toBeFocused();
  await page.keyboard.type('A 42');
  await page.keyboard.press('Enter');
  await expect(card).toBeHidden();
  await expect(address(page)).toBeFocused();

  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/login?don=A%2042');
  expect(await workspace.call('variables.local', { scope: local })).toHaveLength(1);

  await page.keyboard.press('Alt+Enter');
  await expect(card.getByText('Temporary value', { exact: true })).toBeVisible();
  await card.getByRole('button', { name: 'Máy tôi' }).click();
  await expect(page.getByText('{{mã đơn}} is set')).toBeVisible();
  await send(page).click();
  await expect.poll(() => server.received.length).toBe(2);
  expect(server.received.at(-1)?.path).toBe('/login?don=A%2042');
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Alt+Enter');
  await expect(card.getByText('Máy tôi')).toBeVisible();
});

test('type a value in the variable card and press Send at once: that value is sent', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).fill('{{host}}/login?a={{lạ}}');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Alt+Enter');
  await expect(page.getByRole('dialog', { name: 'Variable lạ' })).toBeVisible();
  await page.keyboard.type('abc');
  await send(page).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/login?a=abc');

  await page.getByText('200 OK').waitFor();
  await address(page).fill('http://127.0.0.1:8181/login?a=1');
  await page.keyboard.press('Shift+ArrowLeft');
  await page.keyboard.press('Meta+Alt+e');
  const dialog = page.getByRole('dialog', { name: 'Save to variable' });
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('một');
  await expect(
    dialog.getByRole('checkbox', { name: /Also replace 1 other identical place/ }),
  ).not.toBeChecked();
  await dialog.getByRole('checkbox', { name: /Also replace 1 other identical place/ }).click();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(address(page)).toHaveValue('http://127.0.0.{{một}}:8181/login?a={{một}}');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(address(page)).toHaveValue('http://127.0.0.1:8181/login?a=1');
});

test('store a token picked in the response into a secret variable and use it in another request', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await send(page).click();
  const token = page
    .getByRole('region', { name: 'Response body' })
    .getByText('"abc123"')
    .filter({ visible: true });
  await token.click();
  await expect(page.getByText('$.token', { exact: true })).toBeVisible();
  await token.dblclick({ position: { x: 20, y: 6 } });
  await token.click({ button: 'right', position: { x: 20, y: 6 } });
  await page.getByRole('menuitem', { name: 'Save selection to variable…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Save to variable' });
  await expect(dialog.getByRole('textbox', { name: 'Variable name' })).toHaveValue('token');
  await expect(dialog.getByRole('switch', { name: 'Secret' })).toBeChecked();
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('phiên');
  await dialog.getByRole('switch', { name: 'Secret' }).click();
  await expect(dialog.getByText('••••••••')).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved to {{phiên}}')).toBeVisible();

  await openRequest(page, /Danh sách sách/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('&t={{phiên}}');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.at(-1)?.path).toContain('t=abc123');
  const list = await workspace.call('variables.visible', { environment: local });
  expect(list.find(({ name }) => name === 'phiên')).toMatchObject({ secret: true, value: null });
});

test('selected text: URL encode, and create a variable replacing identical places', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('?a=x&b=Giày da');
  for (let step = 0; step < 7; step++) await page.keyboard.press('Shift+ArrowLeft');
  await address(page).click({ button: 'right', position: { x: 200, y: 14 } });
  await page.getByRole('menuitem', { name: 'URL-encode' }).click();
  await expect(address(page)).toHaveValue('{{host}}/login?a=x&b=Gi%C3%A0y%20da');

  await address(page).fill('{{host}}/login?a=x&b=Giày da&c=Giày da');
  await page.keyboard.press('End');
  for (let step = 0; step < 7; step++) await page.keyboard.press('Shift+ArrowLeft');
  await page.keyboard.press('Meta+Alt+e');
  const dialog = page.getByRole('dialog', { name: 'Save to variable' });
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('mặt hàng');
  await expect(
    dialog.getByRole('checkbox', { name: 'Also replace 1 other identical place in this request' }),
  ).toBeChecked();
  await page.keyboard.press('Enter');
  await expect(address(page)).toHaveValue('{{host}}/login?a=x&b={{mặt hàng}}&c={{mặt hàng}}');
});

test('a request with a prompt asks before sending, and resending from history asks too', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).fill('{{host}}/login?otp={{?Mã OTP}}&kho={{?Kho|HN|SG}}');
  await address(page).press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Fill in before sending' });
  await expect(dialog.getByRole('textbox', { name: 'Mã OTP' })).toBeFocused();
  expect(server.received).toHaveLength(0);
  await page.keyboard.type('493 021');
  await dialog.getByRole('combobox', { name: 'Kho' }).click();
  await page.getByRole('option', { name: 'SG' }).click();
  await dialog.getByRole('button', { name: 'Send' }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/login?otp=493%20021&kho=SG');

  await address(page).press('Meta+Enter');
  await expect(dialog.getByRole('textbox', { name: 'Mã OTP' })).toHaveValue('493 021');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(server.received).toHaveLength(1);

  await page.getByRole('navigation').getByRole('button', { name: 'History', exact: true }).click();
  await page
    .getByRole('listbox', { name: 'Sends', exact: true })
    .getByRole('option')
    .first()
    .click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Send again' }).click();
  await dialog.getByRole('textbox', { name: 'Mã OTP' }).fill('7');
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.at(-1)?.path).toBe('/login?otp=7&kho=SG');
});

test('production environment: the Send button has a colored border and asks before a POST', async ({
  openApp,
  workspace,
  server,
}) => {
  const { production } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: production });
  const page = await openApp();
  await openSection(page, 'Environments');
  await page.getByRole('button', { name: 'Production', exact: true }).first().dblclick();
  await page.getByRole('checkbox', { name: 'Production environment, handle with care' }).click();
  await page
    .getByRole('checkbox', { name: 'Ask before sending a request that may change data' })
    .click();
  await page.keyboard.press('Meta+s');

  await openRequest(page, /Thêm sách/);
  await expect(page.getByTitle('Using a production environment: Production')).toBeVisible();
  await send(page).click();
  const dialog = page.getByRole('dialog', { name: 'Send POST in Production?' });
  await expect(dialog.getByRole('button', { name: 'Cancel', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  expect(server.received).toHaveLength(0);
  await send(page).click();
  await dialog.getByRole('button', { name: 'Send anyway' }).click();
  await expect.poll(() => server.received.at(-1)?.method).toBe('POST');
});

test("take a token from a sign-in request's response, saying clearly when there is none", async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openRequest(page, /Danh sách sách/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('&t={{$res');
  await page.getByRole('option', { name: /\$response/ }).click();
  const dialog = page.getByRole('dialog', { name: "Take from another request's response" });
  await dialog.getByRole('combobox', { name: 'Request' }).click();
  await expect(page.getByRole('combobox', { name: 'Find a request' })).toBeFocused();
  await page.keyboard.type('dang nhap');
  await page.keyboard.press('Enter');
  await expect(dialog.getByText('This request has no response yet.')).toBeVisible();
  await dialog.getByRole('button', { name: 'Send this request' }).click();
  await dialog.getByRole('button', { name: 'Choose $.token' }).click();
  await expect(dialog.getByRole('textbox', { name: 'Which part' })).toHaveValue('$.token');
  await dialog.getByRole('button', { name: 'Insert' }).click();
  await expect(address(page)).toHaveValue(
    /&t=\{\{\$response\('Đăng nhập #\w{8}', '\$\.token'\)\}\}$/,
  );
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.at(-1)?.path).toContain('t=abc123');
  expect(server.received).toHaveLength(2);

  await address(page).fill("{{host}}/books?t={{$response('Thêm sách', '$.id')}}");
  await page.keyboard.press('Enter');
  await expect(page.getByText("The request wasn't sent")).toBeVisible();
  await expect(page.getByText(/there is no response of Thêm sách yet/)).toBeVisible();
  await address(page).fill('{{host}}/books?h={{page | sha');
  await page.keyboard.press('End');
  await page.keyboard.type('256');
  await page.getByRole('option', { name: /^sha256/ }).click();
  await page.keyboard.press('Enter');
  await expect
    .poll(() => server.received.at(-1)?.path)
    .toContain('h=6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b');
});

test('rename a variable everywhere it is used, scripts and unsaved text included, resend right, then undo', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection } = await fillSample(workspace, server.url);
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Dùng nhiều chỗ',
        method: 'POST',
        url: '{{host}}/echo',
        params: [blankField({ name: 'từ', value: '{{host | base64}}' })],
        headers: [blankField({ name: 'X-Origin', value: '{{host}}' })],
        body: { ...blankRequest({}).body, type: 'text', text: 'tới {{host}} 🚚' },
        scripts: {
          beforeRequest:
            "pm.request.headers.upsert({ key: 'X-Script', value: pm.collectionVariables.get('host') });",
          afterResponse: '',
        },
      }),
    },
    { parent: collection },
  );
  const page = await openApp();
  await openRequest(page, /Dùng nhiều chỗ/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('&thêm=1');

  await page.getByRole('treeitem', { name: /API cửa hàng/ }).dblclick();
  await page
    .getByRole('tab', { name: /^Variables/ })
    .filter({ visible: true })
    .click();
  const name = page.getByRole('combobox', { name: 'Name, row 1' }).filter({ visible: true });
  await name.click();
  await page.keyboard.press('F2');
  const dialog = page.getByRole('dialog', { name: 'Rename variable host' });
  await expect(dialog.getByRole('textbox', { name: 'New name' })).toBeFocused();
  const uses = dialog.getByRole('region', { name: 'Dùng nhiều chỗ' }).getByRole('listitem');
  await expect(uses).toHaveCount(5);
  await page.keyboard.type('page');
  await expect(dialog.getByText('already has a variable with this name')).toBeVisible();
  await dialog.getByRole('textbox', { name: 'New name' }).fill('máy chủ');
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('button', { name: /^Rename in/ })).toBeEnabled();
  await page.keyboard.press('Enter');
  await expect(page.getByText('Renamed host to máy chủ')).toBeVisible();
  await expect(name).toHaveValue('máy chủ');

  await page.getByRole('tab', { name: /Dùng nhiều chỗ/ }).click();
  await expect(address(page)).toHaveValue(/^\{\{máy chủ\}\}\/echo.*&thêm=1$/);
  const check = async (count: number) => {
    await send(page).click();
    await expect.poll(() => server.received.length).toBe(count);
    const { path, headers, body } = server.received.at(-1) ?? {};
    expect(path).toContain('th%C3%AAm=1');
    expect(path).toContain(btoa(server.url));
    expect(headers).toMatchObject({ 'x-origin': server.url, 'x-script': server.url });
    expect(body).toBe(`tới ${server.url} 🚚`);
  };
  await check(1);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(address(page)).toHaveValue(/^\{\{host\}\}\/echo.*&thêm=1$/);
  await check(2);
  const { variables } = (await workspace.call('item.read', { id: collection })).doc as {
    variables: { name: string }[];
  };
  expect(variables.map((one) => one.name)).toEqual(['host', 'page']);
});

test('rename a secret variable in the table then update uses, without losing the value just entered', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await page.keyboard.press('Meta+e');
  await page.getByRole('button', { name: 'More actions for Máy tôi' }).click();
  await page.getByRole('menuitem', { name: 'Open', exact: true }).click();
  await page.getByRole('combobox', { name: 'Name, row 2' }).fill('khóa');
  await page.getByLabel('Secret value, row 2').click();
  const follow = page.getByRole('button', { name: 'Update them…' });
  await expect(follow).toBeVisible();
  await page.keyboard.type('bi-mat-2');
  await page.keyboard.press('Enter');
  const kept = async () => {
    const values = await workspace.call('variables.local', { scope: local });
    return values.map(({ name }) => name);
  };
  await expect.poll(kept).toEqual(['khóa', 'token']);
  await follow.click();
  const dialog = page.getByRole('dialog', { name: 'Rename variable token' });
  await expect(dialog.getByRole('textbox', { name: 'New name' })).toHaveValue('khóa');
  await dialog.getByRole('button', { name: /^Rename in/ }).click();
  await expect(page.getByText('Renamed token to khóa')).toBeVisible();
  expect(await kept()).toEqual(['khóa']);

  await openRequest(page, /Đăng nhập/);
  await send(page).click();
  await expect.poll(() => server.received.length).toBe(1);
  expect(server.received[0]?.headers.authorization).toBe('Bearer bi-mat-2');
});

test('the Variables panel: gather variables to fill, switch environment, add variables, then write values to the shared file', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).fill('{{host}}/login?a={{mã | base64}}&b={{?Mã OTP}}');
  if (!(await page.getByRole('combobox', { name: 'Active environment' }).isVisible())) {
    await page.getByRole('button', { name: 'Variables', exact: true }).last().click();
  }
  const used = page.getByRole('region', { name: 'Used by this request' });
  const lacking = used.locator('[data-lacking]');
  await expect(lacking).toHaveCount(2);
  await expect(used.getByText('2 need a value')).toBeVisible();
  await expect(lacking.filter({ hasText: 'token' })).toBeVisible();
  await page.getByRole('combobox', { name: 'Active environment' }).click();
  await page.getByRole('option', { name: 'Máy tôi' }).click();
  await expect(lacking).toHaveCount(1);
  await expect(lacking.getByText('mã', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Add variable or secret' }).click();
  await page.getByRole('menuitem', { name: 'Add variable' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add variable' });
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('mã');
  await dialog.getByRole('textbox', { name: 'Value' }).fill('A42');
  await page.keyboard.press('Enter');
  await expect(lacking).toHaveCount(0);
  const read = async () => (await workspace.call('item.read', { id: local })).doc;
  expect(JSON.stringify(await read())).not.toContain('A42');

  await page.getByRole('button', { name: 'Open Máy tôi' }).click();
  const own = page.getByRole('region', { name: 'Only on this machine' });
  await expect(own.getByText('A42')).toBeVisible();
  await own.getByRole('button', { name: 'Write to file' }).click();
  await expect(own).toBeHidden();
  await page.keyboard.press('Meta+s');
  await expect.poll(async () => JSON.stringify(await read())).toContain('A42');
});

test('a multiline secret is shown and edited in the Variables panel without losing its line breaks', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  const pem = 'first line\nsecond line\nthird line';
  const { doc } = await workspace.call('item.read', { id: local });
  if (doc.kind !== 'environment') throw new Error('không phải environments');
  const key = { name: 'key', value: null, secret: true, enabled: true, description: '' };
  const variables = [...doc.variables, key];
  await workspace.call('item.save', { id: local, doc: { ...doc, variables } });
  await workspace.call('variables.set', { scope: local, name: 'key', value: pem, secret: true });
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await openRequest(page, /Danh sách sách/);
  await page.getByRole('button', { name: 'Request variables' }).click();
  const panel = page.getByRole('complementary', { name: 'Variables' });
  await panel.getByRole('button', { name: /^key/ }).first().click();
  const box = panel.getByRole('textbox', { name: 'Value of key' });
  await panel.getByRole('button', { name: 'Show value' }).click();
  await expect(box).toHaveValue(pem);
  await box.press('Meta+ArrowDown');
  await box.press('End');
  await box.press('Shift+Enter');
  await page.keyboard.type('fourth');
  await box.press('Enter');
  await expect
    .poll(() => workspace.call('variables.reveal', { scope: local, name: 'key' }))
    .toBe(`${pem}\nfourth`);
});

test('pasting a multiline key into an empty secret box keeps it open and stores every line', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  const { doc } = await workspace.call('item.read', { id: local });
  if (doc.kind !== 'environment') throw new Error('không phải environments');
  const key = { name: 'key', value: null, secret: true, enabled: true, description: '' };
  const variables = [...doc.variables, key];
  await workspace.call('item.save', { id: local, doc: { ...doc, variables } });
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await openRequest(page, /Danh sách sách/);
  await page.getByRole('button', { name: 'Request variables' }).click();
  const panel = page.getByRole('complementary', { name: 'Variables' });
  await panel.getByRole('button', { name: /^key/ }).first().click();
  const box = panel.getByRole('textbox', { name: 'Value of key' });
  await expect(box).toHaveAttribute('type', 'password');
  await box.evaluate((field) => {
    const data = new DataTransfer();
    data.setData('text/plain', 'first line\nsecond line');
    const paste = { clipboardData: data, bubbles: true, cancelable: true };
    field.dispatchEvent(new ClipboardEvent('paste', paste));
  });
  await expect(box).toBeFocused();
  await expect(box).toHaveAttribute('data-masked', 'true');
  await page.keyboard.type(' end');
  await page.keyboard.press('Enter');
  await expect
    .poll(() => workspace.call('variables.reveal', { scope: local, name: 'key' }))
    .toBe('first line\nsecond line end');
});

test('a narrow window still shows every line of a secret and the button that shows it', async ({
  openApp,
  workspace,
  page,
}) => {
  await page.setViewportSize({ width: 880, height: 700 });
  const token = { name: 'token', value: null, secret: true, enabled: true, description: '' };
  const env = { kind: 'environment' as const, ...blankEnvironment('Dev'), variables: [token] };
  const scope = await workspace.add(env);
  const value = `${'a'.repeat(64)}\nlast line`;
  await workspace.call('variables.set', { scope, name: 'token', value, secret: true });
  await openApp();
  await openSection(page, 'Environments');
  await page.getByTestId('sidebar').getByText('Dev').dblclick();
  await page.getByRole('button', { name: 'Show value' }).click();
  const box = page.getByLabel('Secret value, row 1');
  await expect(box).toHaveValue(value);
  const hidden = await box.evaluate((field) => field.scrollHeight - field.clientHeight);
  expect(hidden).toBe(0);
});
