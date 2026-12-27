import { readdir, readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { expect, type TestWorkspace, test } from './app';

const fixtures = join(import.meta.dirname, '../../../crates');
const fixture = (path: string) => readFile(join(fixtures, path), 'utf8');

interface Call {
  path: string;
  headers: Record<string, unknown>;
  body: string;
}

const envelope = (body: string) =>
  `<soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/"><soapenv:Body>${body}</soapenv:Body></soapenv:Envelope>`;

const ORDER = { status: 'mới', orderId: 41, customer: 'an' };

/** Server của hệ thống cũ: phát WSDL kèm schema tách riêng, và trả lời SOAP lẫn JSON. */
async function startShop() {
  const calls: Call[] = [];
  const files = new Map<string, string>();
  const answers: Record<string, [string, string]> = {
    '/ws/kho': ['text/xml', envelope('<kq><ma>A-1</ma><con>12</con></kq>')],
    '/soap': [
      'text/xml',
      envelope('<s:loginResponse xmlns:s="urn:shop"><s:token>phiên-7</s:token></s:loginResponse>'),
    ],
    '/api/orders': ['application/json', JSON.stringify(ORDER)],
    '/login': ['application/json', JSON.stringify({ token: 'phien-9' })],
    '/orders': ['application/json', JSON.stringify(ORDER)],
  };
  const server = createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const path = request.url ?? '/';
    const file = files.get(path);
    if (file !== undefined) return void response.end(file);
    calls.push({ path, headers: request.headers, body: Buffer.concat(chunks).toString() });
    const [type, content] = answers[path] ?? ['text/plain', 'không có'];
    response.writeHead(answers[path] ? 200 : 404, { 'content-type': type }).end(content);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const port = (server.address() as AddressInfo).port;
  return {
    port,
    url: `http://127.0.0.1:${port}`,
    calls,
    files,
    stop: () =>
      new Promise<void>((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
}

const withShop = test.extend<{ shop: Awaited<ReturnType<typeof startShop>> }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright đòi tham số đầu phải là một object
  shop: async ({}, use) => {
    const shop = await startShop();
    await use(shop);
    await shop.stop();
  },
});

/** Mọi chữ trong workspace, để chắc mật khẩu của project cũ không nằm ở file nào. */
async function everyFile({ path }: TestWorkspace): Promise<string> {
  const entries = await readdir(path, { recursive: true, withFileTypes: true });
  const texts = entries
    .filter((entry) => entry.isFile())
    .map((entry) => readFile(join(entry.parentPath, entry.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const preview = (page: Page) => page.getByRole('dialog', { name: 'Xem trước khi nhập' });

/** Mỗi tab đã mở giữ khung response của nó, nên chỉ lấy phần đang hiện. */
const shown = (found: Locator) => found.filter({ visible: true });

async function paste(page: Page, text: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  const input = page.getByRole('textbox', { name: /Hoặc dán/ });
  await expect(input).toBeFocused();
  await input.fill(text);
  await page.keyboard.press('Enter');
}

async function pick(page: Page, path: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Chọn file', exact: true }).click();
  await page.getByRole('textbox', { name: 'Đường dẫn đầy đủ' }).fill(path);
  await page.keyboard.press('Enter');
}

async function confirmImport(page: Page): Promise<void> {
  await preview(page).getByRole('button', { name: 'Nhập 1 collection' }).click();
  // Có chỗ cần xem lại thì app liệt kê chúng trước khi trả lại cây.
  await page.getByRole('button', { name: 'Xong', exact: true }).click();
}

/** Mở lần lượt các folder trên cây. */
async function unfold(page: Page, ...names: RegExp[]): Promise<void> {
  for (const name of names) {
    const item = tree(page, name).first();
    await expect(item).toBeVisible();
    // Collection vừa nhập đã mở sẵn, bấm nữa là đóng lại.
    if ((await item.getAttribute('aria-expanded')) !== 'true') await item.click();
  }
}

async function send(page: Page, request: RegExp): Promise<void> {
  await tree(page, request).first().dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(shown(page.getByText('200 OK'))).toBeVisible();
}

async function expectAllPassed(page: Page, count: number): Promise<void> {
  await shown(page.getByRole('tab', { name: /^Kết quả test/ })).click();
  await expect(shown(page.getByText(`Tất cả ${count}`))).toBeVisible();
  await expect(shown(page.getByText(`Đạt ${count}`))).toBeVisible();
}

withShop('dán địa chỉ WSDL, nhập rồi gửi được lời gọi SOAP', async ({ openApp, shop }) => {
  const wsdl = await fixture('spec/tests/fixtures/wsdl/kho.wsdl');
  shop.files.set('/ws/kho.wsdl', wsdl.replaceAll('http://kho.example:8080', shop.url));
  for (const name of ['types.xsd', 'ma.xsd']) {
    shop.files.set(`/ws/xsd/${name}`, await fixture(`spec/tests/fixtures/wsdl/xsd/${name}`));
  }
  const page = await openApp();
  await paste(page, `${shop.url}/ws/kho.wsdl`);
  await expect(preview(page).getByRole('combobox', { name: 'Phiên bản SOAP' })).toBeVisible();
  await confirmImport(page);

  await unfold(page, /KhoService/, /^Soap/);
  await send(page, /TraCuu/);
  const call = shop.calls.at(-1);
  expect(call).toMatchObject({ path: '/ws/kho' });
  expect(call?.headers).toMatchObject({
    soapaction: '"urn:kho/TraCuu"',
    'content-type': 'text/xml; charset=utf-8',
  });
  expect(call?.body).toContain('<soapenv:Body>');
  // Response về một dòng, khung xem xếp lại mỗi phần tử một dòng.
  const body = page.getByRole('textbox', { name: 'Body của response' });
  await expect(body.getByText('<con>12</con>')).toBeVisible();
});

withShop(
  'nhập project SoapUI, giá trị chuyển từ request trước sang request sau',
  async ({ openApp, workspace, bridge, shop }) => {
    const project = await fixture('exchange/tests/fixtures/soapui/shop-soapui-project.xml');
    const file = join(bridge.folder, 'cua-hang-soapui-project.xml');
    await writeFile(file, project.replaceAll('http://shop.test:8088', shop.url));
    const page = await openApp();
    await pick(page, file);
    await confirmImport(page);

    await unfold(page, /Cửa hàng 🛒/, /Bộ đặt hàng/, /Đặt một món/);
    await send(page, /Đăng nhập/);
    await expectAllPassed(page, 3);
    await send(page, /Tạo đơn/);
    await expectAllPassed(page, 1);
    expect(shop.calls.at(-1)?.body).toContain('phiên-7');

    const texts = await everyFile(workspace);
    expect(texts).toContain('A-1');
    expect(texts).not.toContain('Mật-khẩu-1');
    expect(texts).not.toContain('phiên-7');
  },
);

withShop(
  'nhập test plan JMeter, gửi request và các kiểm tra đều đạt',
  async ({ openApp, workspace, bridge, shop }) => {
    const plan = await fixture('exchange/tests/fixtures/jmeter/shop.jmx');
    const file = join(bridge.folder, 'kho.jmx');
    await writeFile(file, plan.replace('shop.test', '127.0.0.1').replace('8088', `${shop.port}`));
    await writeFile(
      join(bridge.folder, 'khach.csv'),
      await fixture('exchange/tests/fixtures/jmeter/customers.csv'),
    );
    const page = await openApp();
    await pick(page, file);
    await confirmImport(page);

    await unfold(page, /Kho hàng 📦/, /Người mua/);
    await send(page, /Đăng nhập/);
    await expectAllPassed(page, 2);
    await unfold(page, /Đơn hàng/);
    await send(page, /Tạo đơn/);
    await expectAllPassed(page, 3);
    expect(shop.calls.at(-1)?.headers).toMatchObject({ authorization: 'Bearer phien-9' });

    const texts = await everyFile(workspace);
    expect(texts).toContain('bà Tám');
    expect(texts).not.toContain('Mật-khẩu-1');
    expect(texts).not.toContain('bí-mật-1');
  },
);
