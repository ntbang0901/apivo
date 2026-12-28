import type { Locator, Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const tabs = (page: Page) => page.getByRole('tablist').first().getByRole('tab');

/** Dán thẳng vào ô, không đi qua bộ nhớ tạm của máy đang chạy test. */
async function paste(input: Locator, text: string): Promise<void> {
  await input.focus();
  await input.evaluate((element: HTMLTextAreaElement, text) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', text);
    const event = new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true });
    if (element.dispatchEvent(event)) document.execCommand('insertText', false, text);
  }, text);
}

test('dán lệnh cURL nhiều dòng vào request mới rồi gửi, server nhận đúng', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await paste(
    address(page),
    `$ curl '${server.url}/books?lang=vi&q=dế%20mèn' \\
  -H 'content-type: application/json; charset=utf-8' \\
  -H 'x-rong;' \\
  -H 'x-client: cửa hàng' \\
  -b 'phiên=s-1; theme=dark' \\
  --data-raw '{"title":"Dế Mèn phiêu lưu ký 🦗","price":9007199254740993}' \\
  --compressed | jq .`,
  );
  await expect(page.getByText('cURL command read')).toBeVisible();
  await expect(page.getByText('Did not run what follows: | jq')).toBeVisible();
  await expect(address(page)).toHaveValue(`${server.url}/books?lang=vi&q=dế%20mèn`);
  await expect(tabs(page)).toHaveCount(1);

  await page.keyboard.press('Enter');
  await expect(page.getByText('201')).toBeVisible();
  const sent = server.received.at(-1);
  expect(sent).toMatchObject({
    method: 'POST',
    path: '/books?lang=vi&q=d%E1%BA%BF%20m%C3%A8n',
    body: '{"title":"Dế Mèn phiêu lưu ký 🦗","price":9007199254740993}',
  });
  expect(sent?.headers['content-type']).toBe('application/json; charset=utf-8');
  const utf8 = (name: string) => Buffer.from(String(sent?.headers[name]), 'latin1').toString();
  expect(utf8('cookie')).toBe('phiên=s-1; theme=dark');
  expect(utf8('x-client')).toBe('cửa hàng');
  expect(utf8('x-rong')).toBe('');
});

test('dán lệnh cURL rồi hoàn tác thì ô lại trống', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await paste(address(page), 'curl -X DELETE https://a.test/books/1');
  await expect(address(page)).toHaveValue('https://a.test/books/1');
  await expect(address(page)).toBeFocused();
  // Chữ gõ thêm được hoàn tác trước, rồi mới tới lần dán.
  await page.keyboard.type('2');
  await expect(address(page)).toHaveValue('https://a.test/books/12');
  await page.keyboard.press('Meta+z');
  await expect(address(page)).toHaveValue('https://a.test/books/1');
  await page.keyboard.press('Meta+z');
  await expect(address(page)).toHaveValue('');
  await expect(page.getByRole('button', { name: 'Method: GET' })).toBeVisible();
});

test('dán lệnh cURL vào request đang có nội dung thì mở tab mới, request cũ còn nguyên', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Đăng nhập' }).dblclick();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await tabs(page).filter({ hasText: 'Đăng nhập' }).click();
  await paste(address(page), `curl ${server.url}/echo -d 'tên=Bưởi'`);
  await expect(tabs(page)).toHaveText([/Đăng nhập/, /echo/, /Danh sách sách/]);
  await expect(address(page)).toHaveValue(`${server.url}/echo`);
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.at(-1)?.body).toBe('t%C3%AAn=B%C6%B0%E1%BB%9Fi');
  // Collection có token, nhưng lệnh không có thì app không tự thêm vào.
  await expect(page.getByText(/Not using the auth of API cửa hàng/)).toBeVisible();

  await tabs(page).filter({ hasText: 'Đăng nhập' }).click();
  await expect(address(page)).toHaveValue('{{host}}/login');
  await page.getByRole('button', { name: 'Put into the open request' }).click();
  await expect(tabs(page)).toHaveText([/Đăng nhập/, /Danh sách sách/]);
  await expect(address(page)).toHaveValue(`${server.url}/echo`);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(address(page)).toHaveValue('{{host}}/login');
});

test('dán nhiều lệnh thì mỗi lệnh một tab, lệnh hỏng thì vẫn dán như chữ', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await paste(
    address(page),
    '# Đơn hàng\ncurl https://a.test/orders\ncurl -X PUT https://a.test/orders/1\n\ncurl https://a.test/users',
  );
  await expect(page.getByText('Opened 3 requests from cURL commands')).toBeVisible();
  await expect(tabs(page)).toHaveText([/\/orders/, /\/orders\/1/, /\/users/]);
  await expect(address(page)).toHaveValue('https://a.test/orders');

  await page.keyboard.press('Meta+t');
  await paste(address(page), "curl 'https://a.test/quên-đóng");
  await expect(page.getByText("Couldn't read the cURL command").first()).toBeVisible();
  await expect(address(page)).toHaveValue("curl 'https://a.test/quên-đóng");
});

test('dán quá nhiều lệnh thì đưa hết vào một collection bằng hộp Nhập', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  const commands = Array.from({ length: 11 }, (_, at) => `curl https://a.test/don/${at + 1}`);
  await paste(address(page), commands.join('\n'));
  await expect(page.getByText(/^11 cURL commands|11 cURL commands/)).toBeVisible();
  await page.getByRole('button', { name: 'Import', exact: true }).click();

  const preview = page.getByRole('dialog', { name: 'Preview import' });
  await expect(preview.getByText(/11 request/).first()).toBeVisible();
  await preview.getByRole('button', { name: /^Import / }).click();
  await expect(preview).toBeHidden();
  await expect(page.getByRole('treeitem', { name: /don\/11/ })).toBeVisible();
});

test('đổi tab ngay sau khi dán lệnh hỏng thì chữ không rơi vào tab khác', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await address(page).fill('https://a.test/giữ-nguyên');
  await page.keyboard.press('Meta+t');
  let answer = () => {};
  const wait = new Promise<void>((done) => {
    answer = done;
  });
  await page.route('**/rpc', async (route) => {
    if (route.request().postData()?.includes('curl.parse')) await wait;
    await route.continue();
  });
  await paste(address(page), "curl 'https://a.test/hỏng");
  await tabs(page).first().click();
  await address(page).focus();
  answer();
  await expect(page.getByText("Couldn't read the cURL command").first()).toBeVisible();
  await expect(address(page)).toHaveValue('https://a.test/giữ-nguyên');
  await tabs(page).last().click();
  await expect(address(page)).toHaveValue("curl 'https://a.test/hỏng");
});
