import { test as base, expect } from './app';
import { startMailServer } from './mailServer';
import { type SyncServer, startSyncServer } from './syncServer';

type Mail = Awaited<ReturnType<typeof startMailServer>>;

const test = base.extend<{ mail: Mail; team: SyncServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  mail: async ({}, use) => {
    const mail = await startMailServer();
    await use(mail);
    mail.stop();
  },
  team: async ({ mail }, use) => {
    const server = await startSyncServer({ mailPort: mail.port });
    await use(server);
    await server.remove();
  },
});

// The page behind the link is on the server's own certificate.
test.use({ ignoreHTTPSErrors: true });

test('a forgotten password is chosen again with the link from the mail', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  mail,
}) => {
  test.setTimeout(90_000);
  const found = await bridge.call('remote.peek', { text: team.invite });
  const at = { server: found.server, address: found.address, pin: found.pin };
  await bridge.call('remote.signIn', {
    ...at,
    login: team.login,
    password: team.password,
    stay: true,
  });
  await openApp();
  const run = async (command: string) => {
    await page.keyboard.press('ControlOrMeta+Shift+P');
    await page
      .getByRole('dialog', { name: 'Quick search' })
      .getByRole('combobox')
      .fill(`> ${command}`);
    await page.keyboard.press('Enter');
  };

  // The person leaves an address on their account while they can still sign in.
  await run('Manage server');
  await page
    .getByRole('navigation', { name: 'Server sections' })
    .getByRole('button', { name: 'My account' })
    .click();
  const account = page.getByRole('region', { name: 'My account' });
  await account.getByRole('button', { name: 'Set email…' }).click();
  const form = page.getByRole('dialog', { name: 'Email for password reset' });
  await form.getByRole('textbox', { name: 'Email' }).fill('an@example.test');
  await form.getByRole('button', { name: 'Save' }).click();
  const asked = page.getByRole('dialog', { name: 'Confirm your password' });
  await asked.getByLabel('Password').fill(team.password);
  await asked.getByRole('button', { name: 'Confirm' }).click();
  await expect(account).toContainText('an@example.test');

  await bridge.call('remote.signOut', { server: found.server });
  await run('Sync with a server');
  const first = page.getByRole('dialog', { name: 'Sync with a server' });
  await first.getByRole('textbox', { name: 'Invite link or server URL' }).fill(team.invite);
  await first.getByRole('button', { name: 'Next' }).click();
  const box = page.getByRole('dialog', { name: 'Sign in to the server' });
  await box.getByRole('button', { name: 'Forgot password?' }).click();
  const reset = page.getByRole('dialog', { name: 'Reset your password' });
  await reset.getByRole('textbox', { name: 'Email' }).fill('an@example.test');
  await reset.getByRole('button', { name: 'Send link' }).click();
  const sent = page.getByRole('dialog', { name: 'Check your mail' });
  await expect.poll(() => mail.mails.length).toBe(1);
  const link = /https:\S+\/reset\?code=\S+/.exec(mail.mails[0] ?? '')?.[0] ?? '';

  // The page behind the link asks for the new password and nothing else.
  const web = await page.context().newPage();
  await web.goto(link);
  await expect(web.getByLabel('New password', { exact: true })).toBeVisible();
  await expect(web.locator('input[name="login"]')).toBeHidden();
  await web.close();

  await sent.getByRole('button', { name: 'I have a reset link' }).click();
  const paste = page.getByRole('dialog', { name: 'I have a reset link' });
  await paste.getByRole('textbox', { name: 'Reset link' }).fill(link);
  await paste.getByRole('button', { name: 'Next' }).click();
  const choose = page.getByRole('dialog', { name: 'Choose a new password' });
  const chosen = 'a passphrase chosen from the mail';
  await choose.getByLabel('New password', { exact: true }).fill(chosen);
  await choose.getByLabel('New password again').fill(chosen);
  await choose.getByRole('button', { name: 'Change password' }).click();
  await expect(choose).toBeHidden();

  await box.getByRole('textbox', { name: 'Username' }).fill(team.login);
  await box.getByLabel('Password', { exact: true }).fill(chosen);
  await box.getByRole('button', { name: 'Sign in' }).click();
  await expect(box).toBeHidden();
  const [server] = await bridge.call('remote.list');
  expect(server?.account?.login).toBe(team.login);
});
