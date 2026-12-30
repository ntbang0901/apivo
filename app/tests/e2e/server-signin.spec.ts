import type { Page } from '@playwright/test';
import { test as base, expect } from './app';
import { type SyncServer, startSyncServer } from './syncServer';

const test = base.extend<{ trusted: SyncServer; own: SyncServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  trusted: async ({}, use) => {
    const server = await startSyncServer({ trusted: true });
    await use(server);
    await server.remove();
  },
  // biome-ignore lint/correctness/noEmptyPattern: as above
  own: async ({}, use) => {
    const server = await startSyncServer();
    await use(server);
    await server.remove();
  },
});

// The app is told to trust the authority; the test's browser is not, and does not need to be.
test.use({ ignoreHTTPSErrors: true });

async function connectTo(page: Page, text: string) {
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page
    .getByRole('dialog', { name: 'Quick search' })
    .getByRole('combobox')
    .fill('> Sync with a server');
  await page.keyboard.press('Enter');
  const first = page.getByRole('dialog', { name: 'Sync with a server' });
  await first.getByRole('textbox', { name: 'Invite link or server URL' }).fill(text);
  await first.getByRole('button', { name: 'Next' }).click();
  return page.getByRole('dialog', { name: 'Sign in to the server' });
}

test('a server this machine trusts is signed in to on its own page in the browser', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  trusted,
}) => {
  const settings = await bridge.call('settings.get');
  await bridge.call('settings.set', {
    settings: { ...settings, caFiles: [trusted.authority ?? ''] },
  });
  await openApp();
  const box = await connectTo(page, trusted.address);
  await expect(box.getByLabel('Password')).toBeHidden();

  const [web] = await Promise.all([
    page.context().waitForEvent('page'),
    box.getByRole('button', { name: 'Open browser' }).click(),
  ]);
  await expect(box).toContainText('Waiting for you to sign in in the browser');
  await expect(web.getByRole('heading', { name: 'Sign in' })).toBeVisible();
  await expect(web.getByRole('main')).toContainText('asking to sign in');
  await web.getByLabel('Username').fill(trusted.login);
  await web.getByLabel('Password').fill('not the password at all');
  await web.getByRole('button', { name: 'Sign in' }).click();
  await expect(web.getByRole('alert')).toHaveText('Wrong username or password.');
  await web.getByLabel('Password').fill(trusted.password);
  await web.getByRole('button', { name: 'Sign in' }).click();
  await expect(web.locator('body')).toContainText('You can close this tab');

  // The app goes on by itself to choosing a workspace.
  await expect(box).toBeHidden();
  const [server] = await bridge.call('remote.list');
  expect(server?.account?.login).toBe(trusted.login);
  const sessions = await bridge.call('remote.sessions', { server: server?.id ?? '' });
  expect(sessions.filter((one) => one.current)).toHaveLength(1);
});

test('a self-signed server is signed in to inside the app and no browser opens', async ({
  page,
  workspace: _,
  openApp,
  own,
}) => {
  await openApp();
  const pages: unknown[] = [];
  page.context().on('page', (opened) => pages.push(opened));
  const box = await connectTo(page, own.invite);
  await box.getByRole('textbox', { name: 'Username' }).fill(own.login);
  await box.getByLabel('Password').fill(own.password);
  await expect(box.getByRole('button', { name: 'Open browser' })).toBeHidden();
  await box.getByRole('button', { name: 'Sign in' }).click();
  await expect(box).toBeHidden();
  expect(pages).toEqual([]);
});
