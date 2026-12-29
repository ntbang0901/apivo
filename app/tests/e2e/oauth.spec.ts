import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { AuthDoc } from '../../src/engine/api';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { test as base, expect, type TestWorkspace } from './app';
import { CLIENT, type Provider, startProvider } from './provider';

const test = base.extend<{ provider: Provider }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  provider: async ({}, use) => {
    const provider = await startProvider();
    await use(provider);
    await provider.stop();
  },
});

const oauth = ({ url }: Provider, grant: string, more: Partial<AuthDoc> = {}): AuthDoc =>
  ({
    type: 'oauth2',
    grant_type: grant,
    authUrl: `${url}/authorize`,
    accessTokenUrl: `${url}/token`,
    deviceAuthUrl: `${url}/device`,
    clientId: CLIENT.id,
    scope: 'sach.doc',
    ...more,
  }) as AuthDoc;

/** A collection with authorization preset, holding a request calling an API that needs a token. */
async function addShop({ add }: TestWorkspace, provider: Provider, auth: AuthDoc | null) {
  const parent = await add({ kind: 'collection', ...blankCollection('Cửa hàng'), auth });
  const request = blankRequest({ name: 'Tôi là ai', url: `${provider.url}/me` });
  return { parent, me: await add({ kind: 'request', ...request }, { parent }) };
}

async function openRequest(page: Page, name = 'Tôi là ai') {
  const collection = page.getByRole('treeitem', { name: /Cửa hàng/ }).first();
  await collection.click();
  await page.getByRole('treeitem', { name }).dblclick();
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeVisible();
  await page.getByRole('tab', { name: 'Authorization' }).filter({ visible: true }).click();
}

const field = (page: Page, name: string) =>
  page.getByRole('combobox', { name, exact: true }).filter({ visible: true });
const button = (page: Page, name: string) =>
  page.getByRole('button', { name, exact: true }).filter({ visible: true });
const ok = (page: Page) => page.getByText('200 OK', { exact: true }).filter({ visible: true });

async function choose(page: Page, label: string, option: string) {
  await field(page, label).click();
  await page.getByRole('option', { name: option }).first().click();
}

/** Every file under `folder` containing one of these words. */
async function filesWith(folder: string, words: string[]): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const paths = entries.filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name));
  const found = await Promise.all(
    paths.map(async (path) => {
      // A temporary file of the app being written can vanish before it is read.
      const content = await readFile(path).catch(() => '');
      return words.some((word) => content.includes(word)) ? path : '';
    }),
  );
  return found.filter(Boolean);
}

test('paste a .well-known address, sign in in the browser, then send with the right token', async ({
  openApp,
  workspace,
  provider,
  bridge,
}) => {
  await addShop(workspace, provider, null);
  const page = await openApp();
  await openRequest(page);
  await choose(page, 'Auth type', 'OAuth 2.0');
  await expect(field(page, 'Grant type')).toContainText('PKCE');
  await field(page, 'Auth URL').fill(`${provider.url}/.well-known/openid-configuration`);
  await expect(field(page, 'Auth URL')).toHaveValue(`${provider.url}/authorize`);
  await expect(field(page, 'Access token URL')).toHaveValue(`${provider.url}/token`);
  await expect(field(page, 'Scope')).toHaveValue('openid profile');
  await expect(page.getByText('Missing Client ID')).toBeVisible();
  await expect(button(page, 'Get token')).toBeDisabled();
  await field(page, 'Client ID').fill(CLIENT.id);
  // A fixed port may be busy when many tests run at once.
  await field(page, 'Callback URL').fill('');

  // Sending with no token: sign in right at the error, then the request is sent again.
  await button(page, 'Send').click();
  await button(page, 'Sign in and send again').click();
  await expect(ok(page)).toBeVisible();
  const [asked] = provider.received.filter(({ path }) => path === '/authorize');
  expect(asked?.query.get('code_challenge_method')).toBe('S256');
  expect(asked?.query.get('redirect_uri')).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/callback$/);
  expect(provider.received.at(-1)?.authorization).toBe(`Bearer ${provider.issued[0]}`);
  await expect(page.getByText('bưởi@example.com')).toBeVisible();

  await page.keyboard.press('Meta+s');
  await expect.poll(() => filesWith(workspace.path, [CLIENT.id])).toHaveLength(1);
  expect(await filesWith(bridge.folder, provider.issued)).toEqual([]);
});

test('an expiring token refreshes itself, and twenty requests at once refresh only once', async ({
  openApp,
  workspace,
  provider,
}) => {
  const { parent, me } = await addShop(
    workspace,
    provider,
    oauth(provider, 'authorization_code_with_pkce'),
  );
  provider.expiresIn = 5;
  const page = await openApp();
  await openRequest(page);
  await button(page, 'Get token').click();
  await expect(button(page, 'Refresh')).toBeVisible();
  expect(provider.grants()).toEqual(['authorization_code']);

  provider.expiresIn = 3600;
  const { doc } = await workspace.call('item.read', { id: me });
  if (doc.kind !== 'request') throw new Error('read the wrong item');
  const { kind: _, ...request } = doc;
  const sent = await Promise.all(
    Array.from({ length: 20 }, (_, at) =>
      workspace.call('request.send', {
        send: `lan-${at}`,
        request: { doc: request, item: me, parent },
      }),
    ),
  );
  expect(sent.map(({ response }) => response?.status)).toEqual(Array(20).fill(200));
  expect(provider.grants()).toEqual(['authorization_code', 'refresh_token']);
  await expect(
    page
      .getByText(/^5\d minutes left$|^59 minutes left$|^60 minutes left$/)
      .filter({ visible: true }),
  ).toBeVisible();
});

test('a provider refusal keeps its reason, and after fixing it works at once', async ({
  openApp,
  workspace,
  provider,
}) => {
  await addShop(workspace, provider, null);
  const page = await openApp();
  await openRequest(page);
  await choose(page, 'Auth type', 'OAuth 2.0');
  await choose(page, 'Grant type', 'Client Credentials');
  await field(page, 'Access token URL').fill(`${provider.url}/token`);
  await field(page, 'Client ID').fill(CLIENT.id);
  await field(page, 'Client secret').fill('sai');
  await button(page, 'Get token').click();
  const card = page.getByRole('region', { name: 'Token', exact: true });
  await expect(card.getByRole('alert')).toContainText('invalid_client');
  await expect(card.getByRole('alert')).toContainText('client secret is wrong');

  // Sending without fetching a token, the app fetches it with nothing else to press.
  await field(page, 'Client secret').fill(CLIENT.secret);
  await button(page, 'Send').click();
  await expect(ok(page)).toBeVisible();
  expect(provider.grants()).toEqual(['client_credentials', 'client_credentials']);
  await expect(button(page, 'Get new token')).toBeVisible();
});

test('narrow window: the failure reason scrolls into view', async ({
  openApp,
  workspace,
  provider,
  page,
}) => {
  await page.setViewportSize({ width: 880, height: 660 });
  const { parent } = await addShop(workspace, provider, null);
  const wrong = oauth(provider, 'client_credentials', { clientSecret: 'sai' });
  const request = blankRequest({ name: 'Sai khóa', url: `${provider.url}/me`, auth: wrong });
  await workspace.add({ kind: 'request', ...request }, { parent });
  await openApp();
  await openRequest(page, 'Sai khóa');
  await button(page, 'Get token').click();
  await expect(page.getByText(/invalid_client/).last()).toBeInViewport({ ratio: 1 });
});

test('callback elsewhere: paste the address; a wrong state is rejected and it keeps waiting', async ({
  openApp,
  workspace,
  provider,
}) => {
  const callback = 'https://cong-ty.example.com/xong';
  await addShop(
    workspace,
    provider,
    oauth(provider, 'authorization_code', { redirect_uri: callback, clientSecret: CLIENT.secret }),
  );
  provider.asksPerson = true;
  const page = await openApp();
  await openRequest(page);
  await button(page, 'Get token').click();
  const dialog = page.getByRole('dialog', { name: 'Sign in to get a token' });
  await expect(dialog.getByText(/This callback URL isn't on your machine/)).toBeVisible();
  await expect.poll(() => provider.received.some(({ path }) => path === '/authorize')).toBe(true);
  const asked = provider.received.find(({ path }) => path === '/authorize')?.query;
  if (!asked) throw new Error('the sign-in page was not opened');
  const back = (state: string | null) =>
    `${callback}?code=${provider.codeFor(asked)}&state=${encodeURIComponent(state ?? '')}`;
  const address = dialog.getByRole('textbox', { name: 'Paste the URL after signing in' });
  await address.fill(back('của người khác'));
  await address.press('Enter');
  await expect(dialog.getByText(/state/)).toBeVisible();
  expect(provider.grants()).toEqual([]);

  await address.fill(back(asked.get('state')));
  await address.press('Enter');
  await expect(dialog).toBeHidden();
  await button(page, 'Send').click();
  await expect(ok(page)).toBeVisible();
});

test('device code: show the code, poll until allowed, and stop polling on cancel', async ({
  openApp,
  workspace,
  provider,
}) => {
  await addShop(workspace, provider, oauth(provider, 'device_code'));
  const page = await openApp();
  await openRequest(page);
  await button(page, 'Get token').click();
  const dialog = page.getByRole('dialog', { name: 'Enter the code to sign in' });
  await expect(dialog.getByRole('status', { name: 'Device code' })).toHaveText('WDJB-MJHT');
  await expect.poll(() => provider.grants().length).toBeGreaterThan(0);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toBeHidden();
  const asked = provider.grants().length;
  await page.waitForTimeout(1500);
  expect(provider.grants().length - asked).toBeLessThanOrEqual(1);

  await button(page, 'Get token').click();
  await expect(dialog).toBeVisible();
  provider.approveDevice();
  await expect(dialog).toBeHidden();
  await expect(button(page, 'Get new token')).toBeVisible();
});

test('take the token from a sign-in request: click where it is, and a 401 signs in again by itself', async ({
  openApp,
  workspace,
  provider,
}) => {
  const { parent } = await addShop(workspace, provider, null);
  const login = blankRequest({
    name: 'Đăng nhập cửa hàng',
    method: 'POST',
    url: `${provider.url}/dang-nhap`,
  });
  await workspace.add({ kind: 'request', ...login }, { parent });
  const page = await openApp();
  await openRequest(page);
  await choose(page, 'Auth type', 'From a login request');
  await button(page, 'Choose request').click();
  const picker = page.getByRole('dialog', { name: 'Choose the login request' });
  await picker.getByRole('searchbox').fill('cua hang');
  await picker.getByText('Đăng nhập cửa hàng').click();
  await picker.getByRole('button', { name: 'Use this request' }).click();
  await button(page, 'Pick from a sample response').click();
  const sample = page.getByRole('dialog', { name: 'Choose where the token is' });
  await expect(sample.getByRole('radio', { name: /\$\.data\.token/ })).toBeChecked();
  await expect(sample).not.toContainText(provider.issued[0] ?? 'chưa có');
  await sample.getByRole('button', { name: 'Use this value' }).click();
  await expect(field(page, 'Located at')).toHaveValue('$.data.token');

  const logins = () => provider.received.filter(({ path }) => path === '/dang-nhap').length;
  provider.expiresIn = 1;
  await button(page, 'Send').click();
  await expect(ok(page)).toBeVisible();
  expect(logins()).toBe(2);
  await page.waitForTimeout(1200);
  provider.expiresIn = 3600;
  await button(page, 'Send').click();
  await expect.poll(logins).toBe(3);
  await expect(ok(page)).toBeVisible();
});

test('the token list: view inside, values masked until pressed, deleting asks', async ({
  openApp,
  workspace,
  provider,
}) => {
  await addShop(
    workspace,
    provider,
    oauth(provider, 'password_credentials', {
      username: 'bưởi',
      password: 'mật khẩu 🔑',
      clientSecret: CLIENT.secret,
    }),
  );
  const page = await openApp();
  await openRequest(page);
  await button(page, 'Get token').click();
  await button(page, 'Details').click();
  const pane = page.getByRole('region', { name: 'bưởi@example.com' });
  await expect(pane.getByText('Trần Thị Bưởi 🍊')).toBeVisible();
  const [access = ''] = provider.issued;
  await expect(pane).not.toContainText(access.slice(0, 40));
  await pane.getByRole('button', { name: 'Show Access token' }).click();
  await expect(pane).toContainText(access.slice(0, 40));

  await page.getByRole('listbox', { name: 'Token' }).press('Delete');
  await page.getByRole('button', { name: 'Delete', exact: true }).last().click();
  await expect(page.getByText('No tokens yet')).toBeVisible();
});
