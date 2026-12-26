import {
  blankCollection,
  blankEnvironment,
  blankFolder,
  blankRequest,
  type DocOf,
} from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, test } from './app';
import { fillSample } from './sample';

test('bấm đúp vào nút mở hộp thoại thì hộp thoại còn đó, bấm ra nền mới đóng', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Dữ liệu' }).click();
  await page.getByRole('button', { name: 'Xuất cài đặt…' }).dblclick();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await page.waitForTimeout(300);
  await expect(dialog).toBeVisible();
  await page.mouse.click(10, 300);
  await expect(dialog).toHaveCount(0);
});

test.describe('cửa sổ 880 px phóng 150%', () => {
  test.use({ viewport: { width: 880, height: 700 } });

  test('tới được mọi mục của response bằng chuột và bàn phím', async ({
    openApp,
    workspace,
    server,
  }) => {
    const { list } = await fillSample(workspace, server.url);
    const { doc, revision } = await workspace.call('item.read', { id: list });
    const examples = [exampleOf('Mốc cũ', { baseline: true })];
    const saved = { ...(doc as DocOf<'request'>), examples };
    await workspace.call('item.save', { id: list, doc: saved, revision });
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('button', { name: 'Collections', exact: true }).click();
    await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).click();
    await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Meta+Enter');
    const bar = page.getByRole('tablist', { name: 'Các mục của response' });
    await expect(page.getByText('200 OK', { exact: true }).first()).toBeVisible();

    const more = bar.locator('..').getByRole('button', { name: 'Mục khác' });
    for (const name of ['Cookies', 'Kiểm tra', 'Mạng']) {
      const tab = bar.getByRole('tab', { name: new RegExp(`^${name}`) });
      if (await tab.isVisible()) {
        await tab.click();
      } else {
        await more.click();
        await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
      }
      await expect(tab).toHaveAttribute('aria-selected', 'true');
      await expect(tab).toBeInViewport({ ratio: 1 });
    }

    await bar.getByRole('tab', { selected: true }).focus();
    await page.keyboard.press('Home');
    const first = bar.getByRole('tab').first();
    await expect(first).toHaveAttribute('aria-selected', 'true');
    if (await more.isVisible()) {
      await page.keyboard.press('Tab');
      await expect(more).toBeFocused();
      await page.keyboard.press('Enter');
      await page.keyboard.press('End');
      await page.keyboard.press('Enter');
test.describe('cửa sổ phóng 150%', () => {
  test.use({ viewport: { width: 1440, height: 900 } });

  test('khung response thấp: đổi mục và cuộn body thì hàng tên mục đứng yên', async ({
    openApp,
    workspace,
    server,
  }) => {
    await fillSample(workspace, server.url);
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).click();
    await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
    await page.keyboard.press('Meta+Enter');
    const bar = page.getByRole('tablist', { name: 'Các mục của response' });
    await bar.getByRole('tab', { name: 'Headers' }).click();
    const place = () => bar.locator('../..').boundingBox();
    const before = await place();
    await bar.getByRole('tab', { name: 'Body' }).click();
    await expect(
      page.getByRole('button', { name: 'JSON' }).filter({ visible: true }),
    ).toBeVisible();
    expect(await place()).toEqual(before);
    await page.mouse.move((before?.x ?? 0) + 60, (before?.y ?? 0) + 70);
    await page.mouse.wheel(0, 400);
    await page.waitForTimeout(200);
    expect(await place()).toEqual(before);
  });
});

      await expect(bar.getByRole('tab', { selected: true })).toBeInViewport({ ratio: 1 });
      await expect(first).toHaveAttribute('aria-selected', 'false');
    }
  });
});

test.describe('thông báo ở cửa sổ hẹp', () => {
  test.use({ viewport: { width: 880, height: 700 } });

  test('lời báo đang hiện không che nút chính của hộp thoại', async ({ openApp, workspace }) => {
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('button', { name: 'Cookie', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Thêm cookie' });
    const add = async (name: string) => {
      await page.getByRole('button', { name: 'Thêm cookie' }).click();
      await dialog.getByLabel('Tên', { exact: true }).fill(name);
      await dialog.getByLabel('Giá trị', { exact: true }).fill('1');
      await dialog.getByLabel('Tên miền', { exact: true }).fill('api.example.com');
    };
    await add('a');
    await dialog.getByRole('button', { name: 'Thêm', exact: true }).click();
    await expect(page.getByText('Đã thêm cookie “a”')).toBeVisible();
    await add('b');
    await expect(page.getByText('Đã thêm cookie “a”')).toBeVisible();
    await dialog.getByRole('button', { name: 'Thêm', exact: true }).click({ timeout: 1000 });
    await expect(page.getByText('Đã thêm cookie “b”')).toBeVisible();
  });
});

test.describe('thông báo dài ở cửa sổ thấp', () => {
  test.use({ viewport: { width: 880, height: 600 } });

  test('lời báo nhiều dòng không che nút đóng ở góc hộp thoại', async ({ openApp, workspace }) => {
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('button', { name: 'Cookie', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Thêm cookie', exact: true });
    await page.getByRole('button', { name: 'Thêm cookie' }).click();
    await dialog.getByLabel('Tên', { exact: true }).fill('ten-cookie-rat-dai-'.repeat(8));
    await dialog.getByLabel('Giá trị', { exact: true }).fill('1');
    await dialog.getByLabel('Tên miền', { exact: true }).fill('api.example.com');
    await dialog.getByRole('button', { name: 'Thêm', exact: true }).click();
    await page.getByRole('button', { name: 'Thêm cookie' }).click();
    await expect(page.getByText(/^Đã thêm cookie/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Đóng', exact: true }).click({ timeout: 1000 });
    await expect(dialog).toHaveCount(0);
  });
});

test('mật khẩu gõ thẳng ở khung xác thực bị che, bấm mắt mới thấy', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('API') });
  const request = blankRequest();
  await workspace.add(
    { kind: 'request', ...request, name: 'Đăng nhập', auth: { type: 'basic' } },
    { parent: shop },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page.getByRole('tab', { name: 'Xác thực' }).click();
  const field = page.getByRole('combobox', { name: 'Mật khẩu', exact: true });
  await field.fill('mo-khoa-{{ma}}');
  const masked = () =>
    field.evaluate((input) =>
      [...(input.parentElement?.querySelectorAll('[aria-hidden] span') ?? [])]
        .filter(
          (part) => getComputedStyle(part).getPropertyValue('-webkit-text-security') === 'disc',
        )
        .map((part) => part.textContent)
        .join(''),
    );
  expect(await masked()).toBe('mo-khoa-');
  await page.getByRole('button', { name: 'Hiện giá trị' }).click();
  expect(await masked()).toBe('');
});

test('khóa riêng gõ thẳng trong khung nhiều dòng cũng bị che tới khi bấm hiện', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('API') });
  const auth = { type: 'jwt', algorithm: 'RS256', privateKey: 'dong-mot\n{{duoi}} dong-hai' };
  await workspace.add({ kind: 'request', ...blankRequest(), name: 'Ký', auth }, { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API/ }).click();
  await page.getByRole('treeitem', { name: /Ký/ }).dblclick();
  await page.getByRole('tab', { name: 'Xác thực' }).click();
  const field = page.getByRole('textbox', { name: 'Khóa riêng' });
  /** Những chữ đang đọc được trên màn hình. */
  const readable = () =>
    field.evaluate((content) => {
      const words = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
      let seen = '';
      for (let node = words.nextNode(); node; node = words.nextNode()) {
        const parent = node.parentElement as HTMLElement;
        const hidden = getComputedStyle(parent).getPropertyValue('-webkit-text-security');
        if (hidden !== 'disc') seen += node.textContent;
      }
      return seen;
    });
  await expect.poll(readable).toBe('{{duoi}}');
  await field.press('Meta+ArrowDown');
  await page.keyboard.type(' them');
  await expect.poll(readable).toBe('{{duoi}}');
  await page.getByRole('button', { name: 'Hiện giá trị' }).click();
  await expect.poll(readable).toBe('dong-mot{{duoi}} dong-hai them');
});

test('trang cài đặt không cuộn ngang dù đường dẫn dài và khung hẹp', async ({ openApp }) => {
  const page = await openApp();
  await page.setViewportSize({ width: 960, height: 640 });
  await page.keyboard.press('Meta+Comma');
  for (const name of ['Phím tắt', 'Dữ liệu']) {
    await page.getByRole('button', { name, exact: true }).click();
    await expect(page.getByRole('heading', { name, exact: true })).toBeVisible();
    const scrolled = await page.evaluate(
      () =>
        Array.from(document.querySelectorAll('*')).filter((element) => {
          const { overflowX } = getComputedStyle(element);
          return /auto|scroll/.test(overflowX) && element.scrollWidth - element.clientWidth > 1;
        }).length,
    );
    expect(scrolled).toBe(0);
  }
});

test('request và folder tên rỗng thấy được và mở được ở cây, tab, lịch sử', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', url: `${server.url}/books` }) },
    { parent: folder },
  );
  const page = await openApp();
  const tree = page.getByRole('tree');
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await tree.getByRole('treeitem', { name: /Chưa đặt tên/ }).click();
  await tree.getByRole('treeitem', { name: /GET.*Chưa đặt tên/ }).dblclick();
  const tab = page.getByRole('tablist', { name: 'Các tab' }).getByRole('tab', {
    name: /Chưa đặt tên/,
  });
  await expect(tab.last()).toHaveAttribute('aria-selected', 'true');
  const name = page.getByRole('textbox', { name: 'Tên request' });
  await expect(name).toHaveValue('');
  await expect(name).toHaveAttribute('placeholder', 'Chưa đặt tên');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).first()).toBeVisible();

  await page.getByRole('button', { name: 'Lịch sử', exact: true }).click();
  const sent = page.getByRole('option', { name: /Chưa đặt tên/ });
  await sent.click();
  await expect(sent).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: folder });
  expect(doc.name).toBe('');
});

test('tên rỗng vẫn đọc được ở khung xác thực, cấu hình chạy, kết quả chạy và chỗ tìm', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection(''),
    auth: { type: 'bearer', token: 'abc' },
  });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', url: `${server.url}/books` }) },
    { parent: folder },
  );
  const page = await openApp();
  const tree = page.getByRole('tree');
  await tree.getByRole('treeitem').first().click();
  await tree.getByRole('treeitem').nth(1).click();
  await tree.getByRole('treeitem').nth(2).dblclick();
  await page.getByRole('tab', { name: 'Xác thực' }).click();
  const from = page.getByRole('paragraph').filter({ hasText: 'đặt ở' }).getByRole('button');
  await expect(from).toHaveText('Chưa đặt tên');

  await tree.getByRole('treeitem').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chạy…' }).click();
  const planned = page.getByRole('listbox', { name: 'Request sẽ chạy' }).getByRole('option');
  await expect(planned).toHaveText([/Chưa đặt tên/, /Chưa đặt tên/]);
  await page.getByRole('button', { name: 'Chạy 1 request' }).click();
  const results = page.getByRole('listbox', { name: 'Kết quả từng request' }).getByRole('option');
  await expect(results).toHaveText([/Chưa đặt tên/, /Chưa đặt tên/]);

  await page.keyboard.press('Meta+Shift+f');
  await page.keyboard.type('books');
  await expect(page.getByTitle('Chưa đặt tên › Chưa đặt tên › Chưa đặt tên')).toBeVisible();
});

test('môi trường tên rỗng vẫn thấy được ở bộ chọn và thanh bên', async ({ openApp, workspace }) => {
  await workspace.add({ kind: 'environment', ...blankEnvironment('') });
  const page = await openApp();
  await page.getByRole('button', { name: /^Môi trường:/ }).click();
  const choice = page
    .getByRole('dialog')
    .getByRole('button', { name: 'Chưa đặt tên', exact: true });
  await choice.click();
  await expect(page.getByRole('button', { name: 'Môi trường: Chưa đặt tên' })).toBeVisible();
  await page.getByRole('button', { name: 'Môi trường', exact: true }).first().click();
  await expect(
    page
      .getByRole('region', { name: 'Môi trường' })
      .getByRole('button', { name: 'Chưa đặt tên', exact: true }),
  ).toBeVisible();
});

test('file .env dài: mở hết lời chú phía trên rồi cuộn thì bảng biến không trống', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Nhập từ file' }).first().click();
  const dialog = page.getByRole('dialog');
  const lines = [
    ...Array.from({ length: 80 }, (_, at) => `GOC_${at}=\${HOST}/${at}`),
    ...Array.from({ length: 2000 }, (_, at) => `BIEN_${at}=${at}`),
  ];
  await dialog.getByRole('textbox').first().fill(lines.join('\n'));
  await dialog.getByRole('textbox').first().press('Meta+Enter');
  await dialog.getByRole('button', { name: /^Xem thêm/ }).click();
  const table = dialog.getByRole('table', { name: 'Biến trong file' });
  await table.hover();
  // Tên biến đang nằm ở giữa khung cuộn sau khi kéo tới nửa danh sách.
  const middle = () =>
    table.evaluate(async (element) => {
      const scroll = element.closest('[data-scroll]') as HTMLElement;
      scroll.scrollTop = scroll.scrollHeight / 2;
      await new Promise((done) => setTimeout(done, 100));
      const box = scroll.getBoundingClientRect();
      const inputs = [...element.querySelectorAll('input')];
      return inputs.filter((input) => {
        const { top, bottom } = input.getBoundingClientRect();
        return top < box.top + box.height / 2 + 30 && bottom > box.top + box.height / 2 - 30;
      }).length;
    });
  await expect.poll(middle).toBeGreaterThan(0);
});

test('sửa một request chưa lưu rồi nhân bản: bản sao gửi đúng chữ vừa sửa', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem', url: `${server.url}/books` }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  const original = page.getByRole('treeitem', { name: /Xem/ });
  await original.dblclick();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('?vua=sua');
  await original.click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Nhân bản/ }).click();
  await page.getByRole('treeitem', { name: /Xem \(bản sao\)/ }).dblclick();
  await expect(address).toHaveText(/books\?vua=sua$/);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter({ visible: true })).toBeVisible();
  await page.getByRole('button', { name: 'Lịch sử', exact: true }).click();
  await expect(page.getByRole('option', { name: /books\?vua=sua/ })).toBeVisible();
});
