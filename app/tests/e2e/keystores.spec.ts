import { execFile } from 'node:child_process';
import { mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import type { Config } from '../../src/engine/api';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { test as base, expect, type TestWorkspace } from './app';
import { commandLine, startBridge } from './bridge';
import {
  AWS_SECRET,
  type FakeVault,
  startAws,
  startTarget,
  startVault,
  TOKEN,
  writeOp,
} from './keystores';

const test = base.extend<{ vault: FakeVault }>({
  bridge: async ({ firstRun }, use) => {
    // `sh` đọc `.profile` của thư mục nhà giả, nên lệnh `op` giả được tìm thấy như lệnh thật.
    const before = process.env.SHELL;
    process.env.SHELL = '/bin/sh';
    process.env.S1POST_KEYSTORE_STALE_MS = '0';
    const bridge = await startBridge(undefined, { firstRun });
    process.env.SHELL = before;
    delete process.env.S1POST_KEYSTORE_STALE_MS;
    await use(bridge);
    await bridge.stop();
  },
  // biome-ignore lint/correctness/noEmptyPattern: Playwright đòi tham số đầu phải là một object
  vault: async ({}, use) => {
    const vault = await startVault();
    await use(vault);
    await vault.stop();
  },
});

const FIRST = 'mat-khau-thu-nhat/A+1';
const SECOND = 'mat-khau-thu-hai-B2';
const THIRD = 'mat-khau-thu-ba-C3';
/** Trường khác của cùng secret: app không biết để che. */
const OTHER = 'truong-khac-khong-duoc-ghi';

const visible = (page: Page, role: 'button' | 'combobox' | 'textbox', name: string) =>
  page.getByRole(role, { name, exact: true }).filter({ visible: true });
const status = (page: Page, text: string) =>
  page.getByText(text, { exact: true }).filter({ visible: true });
const send = (page: Page) => visible(page, 'button', 'Gửi').click();
const openVaultTab = (page: Page) =>
  page.getByRole('contentinfo').getByRole('button', { name: 'Két', exact: true }).click();
const section = (page: Page, name: string) =>
  page.getByRole('radio', { name, exact: true }).filter({ visible: true }).click();
const requestTab = (page: Page) =>
  page.getByRole('tablist', { name: 'Các tab' }).getByRole('tab', { name: /Tạo đơn/ });

async function addRequest(workspace: TestWorkspace, url: string, count = 1) {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Thanh toán') });
  const headers = [blankField({ name: 'X-Khoa', value: '{{vault:Khóa prod}}' })];
  for (let at = 0; at < count; at++) {
    const name = at ? `Đơn ${at}` : 'Tạo đơn';
    const request = blankRequest({ name, url, headers });
    await workspace.add({ kind: 'request', ...request }, { parent });
  }
  return parent;
}

async function openRequest(page: Page) {
  await page.getByRole('treeitem', { name: /Thanh toán/ }).click();
  await page.getByRole('treeitem', { name: /Tạo đơn/ }).dblclick();
  await expect(visible(page, 'textbox', 'Tên request')).toHaveValue('Tạo đơn');
}

/** Kết nối và mục liên kết dựng sẵn qua đúng các lời gọi mà giao diện dùng. */
async function connect(
  workspace: TestWorkspace,
  config: Config,
  place: string,
  credentials: Record<string, string> = {},
) {
  const { id } = await workspace.call('keystore.add', {
    name: 'Kho công ty',
    config,
    credentials,
  });
  await workspace.call('vault.link', { name: 'Khóa prod', store: id, place });
  return id;
}

const hashiCorp = (vault: FakeVault, auth: Record<string, unknown>): Config =>
  ({
    kind: 'hashiCorp',
    address: vault.url,
    namespace: '',
    skipVerify: false,
    auth,
  }) as Config;

/** File nào trong thư mục còn đọc ra được một trong các chữ này. */
async function filesWith(folder: string, words: string[]): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const paths = entries.filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name));
  const found = await Promise.all(
    paths.map(async (path) => {
      const content = await readFile(path).catch(() => Buffer.alloc(0));
      const forms = words.flatMap((word) => [word, Buffer.from(word).toString('base64')]);
      return forms.some((form) => content.includes(form)) ? path : '';
    }),
  );
  return found.filter(Boolean);
}

async function runAll(workspace: TestWorkspace, collection: string) {
  await workspace.call('run.start', { targets: [collection], config: { threads: 4 } as never });
  await expect
    .poll(async () => (await workspace.call('run.list'))[0]?.state, { timeout: 20_000 })
    .not.toBe('running');
}

test('nối Vault bằng token, gửi giá trị mới sau khi đổi, và không để lại nó ở đâu', async ({
  openApp,
  workspace,
  vault,
  bridge,
}) => {
  vault.secrets.set('app/prod', { password: FIRST, note: OTHER });
  let wanted = FIRST;
  const target = await startTarget(() => wanted);
  await addRequest(workspace, `${target.url}/don`);
  const page = await openApp();

  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  await page.getByRole('button', { name: 'Nối kho' }).first().click();
  await page.getByRole('button', { name: /HashiCorp Vault/ }).click();
  const form = page.getByRole('dialog', { name: 'Nối HashiCorp Vault' });
  await expect(form.getByRole('textbox', { name: 'Tên kho' })).toHaveValue('Vault');
  await form.getByRole('textbox', { name: 'Địa chỉ' }).fill(vault.url);
  await form.getByRole('combobox', { name: 'Cách đăng nhập' }).click();
  await page.getByRole('option', { name: 'Dán token' }).click();
  await form.getByLabel('Token', { exact: true }).fill(TOKEN);
  await form.getByRole('button', { name: 'Nối', exact: true }).click();
  await expect(page.getByText('Kho “Vault” đã sẵn sàng')).toBeVisible();
  const row = page.getByRole('listitem').filter({ hasText: 'Chưa mục nào dùng' });
  await expect(row).toContainText('Sẵn sàng');

  await section(page, 'Các mục');
  await page.getByRole('button', { name: 'Thêm vào két' }).last().click();
  const item = page.getByRole('dialog', { name: 'Thêm vào két' });
  await item.getByRole('textbox', { name: 'Tên' }).fill('Khóa prod');
  await item.getByRole('radio', { name: 'Kho ngoài' }).click();
  await item.getByRole('combobox', { name: 'Kết nối' }).click();
  await page.getByRole('option', { name: /Vault/ }).click();
  await item.getByRole('textbox', { name: 'Chỗ lấy trong kho' }).fill('secret/app/prod#password');
  await item.getByRole('button', { name: 'Thử lấy' }).click();
  await expect(item.getByRole('status')).toHaveText(`Lấy được, ${FIRST.length} ký tự`);
  await expect(item.getByRole('textbox', { name: 'Chỗ lấy trong kho' })).toHaveValue(
    'kv2:secret:app/prod#password',
  );
  await expect(item).not.toContainText(FIRST);
  await item.getByRole('button', { name: 'Thêm', exact: true }).click();
  const linked = page.getByRole('row', { name: /Khóa prod/ });
  await expect(linked).toContainText('secret/app/prod#password');
  await expect(linked).toContainText('Vault');

  await openRequest(page);
  await send(page);
  await expect(status(page, '200 OK')).toBeVisible();

  vault.secrets.set('app/prod', { password: SECOND, note: OTHER });
  wanted = SECOND;
  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  await page.getByRole('button', { name: 'Việc khác với Vault' }).click();
  await page.getByRole('menuitem', { name: 'Lấy giá trị mới' }).click();
  await requestTab(page).click();
  await send(page);
  await expect.poll(() => target.received.length).toBe(2);
  await expect(status(page, '200 OK')).toBeVisible();
  expect(target.received[1]?.headers['x-khoa']).toBe(SECOND);

  vault.secrets.set('app/prod', { password: THIRD, note: OTHER });
  wanted = THIRD;
  await send(page);
  await expect(status(page, '401 Unauthorized')).toBeVisible();
  await expect(page.getByText(/“Khóa prod” lấy từ kho cách đây \d+ phút/)).toBeVisible();
  expect(target.received).toHaveLength(3);
  await page.getByRole('button', { name: 'Lấy giá trị mới rồi gửi lại' }).click();
  await expect(status(page, '200 OK')).toBeVisible();

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await expect(log.getByText('GET secret/data/app/prod').first()).toBeVisible();
  const secrets = [FIRST, SECOND, THIRD, OTHER, TOKEN];
  for (const secret of secrets) await expect(log).not.toContainText(secret);
  const kept = JSON.stringify([
    await workspace.call('history.list', {}),
    await workspace.call('console.list'),
    await workspace.call('vault.list'),
  ]);
  for (const secret of secrets) expect(kept).not.toContain(secret);
  expect(await filesWith(bridge.folder, secrets)).toEqual([]);
  await target.stop();
});

test('chưa đăng nhập thì hỏi ngay lúc gửi, đăng nhập xong request tự đi', async ({
  openApp,
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  await addRequest(workspace, `${server.url}/echo`);
  const auth = {
    method: 'oidc',
    mount: '',
    role: '',
    redirect: 'http://127.0.0.1/oidc/callback',
  };
  await connect(workspace, hashiCorp(vault, auth), 'kv2:secret:app/prod#password');
  const page = await openApp();
  await openRequest(page);

  // Không giữ thì đăng nhập xong ngay, hộp hỏi có khi đóng trước lúc kịp nhìn thấy.
  const finishLogin = vault.holdLogin();
  const opened = page.context().waitForEvent('page');
  await send(page);
  const popup = await opened;
  await popup.waitForLoadState();
  const dialog = page.getByRole('dialog', { name: 'Đăng nhập kho “Kho công ty”' });
  await expect(dialog).toContainText('Request đang chờ “Khóa prod”');
  finishLogin();
  await popup.reload();
  await popup.close();
  await expect(status(page, '200 OK')).toBeVisible();
  await expect(dialog).toHaveCount(0);
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);

  // Tải lại trang: tab còn mở, phiên đăng nhập còn đó.
  await openApp();
  await expect(visible(page, 'textbox', 'Tên request')).toHaveValue('Tạo đơn');
  await send(page);
  await expect.poll(() => server.received.length).toBe(2);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  await page.getByRole('button', { name: 'Việc khác với Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Đăng xuất' }).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'Chưa đăng nhập' })).toBeVisible();
  vault.holdLogin();
  await requestTab(page).click();
  await send(page);
  await dialog.getByRole('button', { name: 'Hủy' }).click();
  await expect(page.getByText(/chưa đăng nhập kho "Kho công ty"/i).first()).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Đăng nhập rồi gửi lại' }).filter({ visible: true }),
  ).toBeVisible();
});

test('một lần chạy chỉ đọc secret một lần, và kho chết thì không request nào đi', async ({
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  const collection = await addRequest(workspace, `${server.url}/echo`, 50);
  const id = await connect(
    workspace,
    hashiCorp(vault, { method: 'token', fromFile: false }),
    'kv2:secret:app/prod#password',
    { token: TOKEN },
  );
  await runAll(workspace, collection);
  expect(server.received).toHaveLength(50);
  expect(vault.reads()).toBe(1);

  vault.seal();
  await workspace.call('keystore.forget', { id });
  await runAll(workspace, collection);
  expect(server.received).toHaveLength(50);
  expect(vault.reads()).toBe(2);
});

test('AWS với profile, MFA và role: hỏi mã một lần rồi lấy được', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const aws = await startAws({ user: 'an', password: FIRST });
  const folder = join(bridge.folder, 'nha', '.aws');
  await mkdir(folder, { recursive: true });
  await writeFile(
    join(folder, 'credentials'),
    `[cong-ty]\naws_access_key_id = AKTHU\naws_secret_access_key = ${AWS_SECRET}\n`,
  );
  await addRequest(workspace, `${server.url}/echo`);
  await connect(
    workspace,
    {
      kind: 'aws',
      region: 'ap-southeast-1',
      keys: { source: 'profile', profile: 'cong-ty' },
      mfaSerial: 'arn:aws:iam::123456789012:mfa/an',
      roleArn: 'arn:aws:iam::123456789012:role/doc',
      endpoint: aws.url,
    },
    'app/prod#password',
  );
  const page = await openApp();
  await openRequest(page);
  await send(page);
  const dialog = page.getByRole('dialog', { name: 'Đăng nhập kho “Kho công ty”' });
  const code = dialog.getByRole('textbox', { name: 'Mã 6 số của thiết bị MFA' });
  await code.fill('000000');
  await code.press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('không nhận mã MFA');
  await code.fill('123456');
  await code.press('Enter');
  await expect(status(page, '200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);
  await send(page);
  await expect.poll(() => server.received.length).toBe(2);
  expect(aws.actions()).toEqual([
    'GetSessionToken',
    'GetSessionToken',
    'AssumeRole',
    'GetSecretValue',
  ]);
  expect(
    await filesWith(bridge.folder, [FIRST, 'tam-AssumeRole', 'phien-GetSessionToken']),
  ).toEqual([]);
  await aws.stop();
});

test('lấy qua lệnh op, và nói rõ khi thiếu lệnh hay chưa có tài khoản', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await writeOp(bridge.folder, `printf '%s' '${FIRST}'`);
  await addRequest(workspace, `${server.url}/echo`);
  const id = await connect(
    workspace,
    { kind: 'onePassword', signIn: 'app', account: '' },
    'op://Công ty/Stripe/mật khẩu',
  );
  const page = await openApp();
  await openRequest(page);
  await send(page);
  await expect(status(page, '200 OK')).toBeVisible();
  const received = String(server.received.at(-1)?.headers['x-khoa']);
  expect(received).toBe(FIRST);

  await writeOp(bridge.folder, "echo '[ERROR] No accounts configured' >&2; exit 1");
  await workspace.call('keystore.forget', { id });
  await send(page);
  await expect(page.getByText(/Integrate with 1Password CLI/).first()).toBeVisible();

  await rm(join(bridge.folder, 'nha/.local/bin/op'));
  await send(page);
  await expect(page.getByText(/brew install 1password-cli/).first()).toBeVisible();
  expect(server.received).toHaveLength(1);
});

test('thêm hàng loạt từ một thư mục, rồi xóa kho và hoàn tác', async ({
  openApp,
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  vault.secrets.set('app/stripe', { key: SECOND, webhook: THIRD });
  await addRequest(workspace, `${server.url}/echo`);
  await connect(
    workspace,
    hashiCorp(vault, { method: 'token', fromFile: false }),
    'kv2:secret:app/prod#password',
    { token: TOKEN },
  );
  await workspace.call('vault.add', { name: 'stripe.key', value: 'da-co-san' });
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  await page.getByRole('button', { name: 'Thêm mục từ kho…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Thêm mục từ “Kho công ty”' });
  await dialog.getByRole('button', { name: 'secret/' }).click();
  await dialog.getByRole('button', { name: 'app/' }).click();
  await dialog.getByRole('checkbox', { name: 'Chọn cả 2 mục ở đây' }).click();
  await expect(dialog.getByRole('checkbox', { name: 'stripe' })).toBeChecked();
  await dialog.getByRole('button', { name: /Tiếp/ }).click();
  const list = dialog.getByRole('list', { name: 'Các mục sẽ thêm' });
  await expect(list).toContainText('Đã có: Khóa prod');
  const names = list.getByRole('textbox');
  await expect(names).toHaveCount(2);
  await expect(names.first()).toHaveValue('stripe.key 2');
  await expect(names.last()).toHaveValue('stripe.webhook');
  await expect(dialog).not.toContainText(SECOND);
  await dialog.getByRole('textbox', { name: 'Chỉ gửi tới' }).fill('api.vi-du.vn');
  await dialog.getByRole('button', { name: 'Thêm 2 mục' }).click();
  await expect(page.getByText('Đã thêm 2 mục vào két')).toBeVisible();

  await page.getByRole('button', { name: 'Việc khác với Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Xóa' }).click();
  await expect(page.getByText('3 mục trong két lấy từ kho này nên chưa dùng được.')).toBeVisible();
  await section(page, 'Các mục');
  await expect(page.getByRole('row', { name: /Khóa prod/ })).toContainText('Kho đã bị xóa');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(page.getByRole('row', { name: /Khóa prod/ })).toContainText('Kho công ty');
});

test('nối kho chỉ bằng bàn phím, và phím không rơi ra ngoài khi hộp đổi bước', async ({
  openApp,
  vault,
}) => {
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  await page.getByRole('button', { name: 'Nối kho' }).first().focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: /HashiCorp Vault/ })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('textbox', { name: 'Tên kho' })).toBeFocused();
  await page.keyboard.type('Vault phím');
  await page.keyboard.press('Tab');
  await page.keyboard.type(vault.url);
  await page.getByRole('combobox', { name: 'Cách đăng nhập' }).click();
  await page.getByRole('option', { name: 'Dán token' }).click();
  await page.getByLabel('Token', { exact: true }).fill(TOKEN);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Kho “Vault phím” đã sẵn sàng')).toBeVisible();

  await page.getByRole('button', { name: 'Thêm mục từ kho…' }).press('Enter');
  await page.getByRole('dialog').getByRole('button', { name: 'secret/' }).press('Enter');
  await expect(page.getByRole('dialog').getByText('Ở đây trống')).toBeVisible();
});

test('token hỏng thì kho nói rõ và thay được ngay ở dòng đó', async ({
  openApp,
  workspace,
  vault,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  const token = hashiCorp(vault, { method: 'token', fromFile: false });
  await connect(workspace, token, 'kv2:secret:app/prod#password', { token: 'token-da-het-han' });
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  const row = page.getByRole('listitem').filter({ hasText: 'Kho công ty' });
  await row.getByRole('button', { name: 'Kiểm tra' }).click();
  await expect(row).toContainText('Token đã hết hạn hoặc không dùng được nữa');
  await row.getByRole('button', { name: 'Thay token…' }).click();
  await page.getByLabel('Token mới').fill(TOKEN);
  await page.keyboard.press('Enter');
  await expect(row).toContainText('Liên lạc được, đang đăng nhập là thu');
  await expect(row).toContainText('Sẵn sàng');

  await page.getByRole('button', { name: 'Việc khác với Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Sửa…' }).click();
  await page.getByRole('textbox', { name: 'Địa chỉ' }).fill('https://noi-khac.vi-du.vn');
  await expect(page.getByText(/Địa chỉ đã đổi nên phải gõ lại khóa đăng nhập/)).toBeVisible();
});

test('lần đăng nhập bị dừng ở nơi khác thì hộp nói rõ, và đóng khi kho bị xóa', async ({
  openApp,
  workspace,
  vault,
}) => {
  vault.holdLogin();
  const redirect = 'http://127.0.0.1/oidc/callback';
  const auth = { method: 'oidc', mount: '', role: '', redirect };
  const id = await connect(workspace, hashiCorp(vault, auth), 'kv2:secret:app/prod#password');
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'Kho ngoài');
  const row = page.locator('[data-store="Kho công ty"]');
  await row.getByRole('button', { name: 'Đăng nhập' }).click();
  const dialog = page.getByRole('dialog', { name: 'Đăng nhập kho “Kho công ty”' });
  await expect(dialog.getByRole('button', { name: 'Mở lại trang' })).toBeVisible();
  await expect(row).toContainText('Đang đăng nhập');
  await workspace.call('keystore.cancel', { id });
  await expect(dialog.getByRole('alert')).toContainText('đã bị dừng');
  await dialog.getByRole('button', { name: 'Thử lại' }).click();
  await expect(dialog.getByRole('button', { name: 'Mở lại trang' })).toBeVisible();
  await expect(dialog.getByRole('alert')).toHaveCount(0);
  await workspace.call('keystore.remove', { id });
  await expect(dialog).toHaveCount(0);
});

test('dòng lệnh liên kết, thử và chạy với cùng dữ liệu', async ({
  workspace,
  vault,
  bridge,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  await addRequest(workspace, `${server.url}/echo`);
  await workspace.call('keystore.add', {
    name: 'Kho công ty',
    config: hashiCorp(vault, { method: 'token', fromFile: false }),
    credentials: { token: TOKEN },
  });
  const run = (args: string[]) =>
    promisify(execFile)(commandLine, args, {
      cwd: workspace.path,
      env: {
        PATH: process.env.PATH,
        HOME: join(bridge.folder, 'nha'),
        S1POST_DATA: join(bridge.folder, 'data'),
      },
    });
  await run(['secret', 'link', 'Khóa prod', '--from', 'Kho công ty', '--at', 'secret/app/prod']);
  const checked = await run(['secret', 'check']);
  expect(checked.stdout).toBe(`Khóa prod: lấy được, ${FIRST.length} ký tự\n`);
  const ran = await run(['run', 'collections/thanh-toan']);
  expect(`${ran.stdout}${ran.stderr}`).not.toContain(FIRST);
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);
});
