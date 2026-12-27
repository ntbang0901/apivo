import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('địa chỉ và bảng đi cùng nhau, đoạn đường dẫn, máy chủ thành biến, header tự thêm', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({
    kind: 'collection',
    ...blankCollection('Cửa hàng'),
    variables: [{ name: 'shop', value: server.url, description: '', secret: false, enabled: true }],
  });
  await workspace.add({ kind: 'environment', ...blankEnvironment('Thử') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem sách', url: `${server.url}/books` }) },
    { parent: shop },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Xem sách/ }).dblclick();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });

  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/:bookId?lang=vi');
  const params = page.getByRole('table', { name: 'Params' });
  await expect(params.getByRole('combobox', { name: 'Tên, dòng 1' })).toHaveValue('lang');
  const paths = page.getByRole('table', { name: 'Biến trong đường dẫn' });
  await expect(paths.getByText('Chưa có giá trị, :bookId sẽ được gửi nguyên chữ')).toBeAttached();

  // Bấm vào đoạn trong địa chỉ là tới ô giá trị của nó.
  const value = paths.getByRole('combobox', { name: 'Giá trị, dòng 1' });
  const box = await address.boundingBox();
  const text = await address.inputValue();
  const at = await address.evaluate(
    (input, upTo) => {
      const canvas = document.createElement('canvas').getContext('2d');
      if (!canvas) return 0;
      canvas.font = getComputedStyle(input).font;
      const pad = Number.parseFloat(getComputedStyle(input).paddingLeft);
      return pad + canvas.measureText(upTo).width;
    },
    text.slice(0, text.indexOf(':bookId') + 4),
  );
  await page.mouse.click((box?.x ?? 0) + at, (box?.y ?? 0) + (box?.height ?? 0) / 2);
  await expect(value).toBeFocused();
  await page.keyboard.type('42');
  await expect(page.getByText('Sẽ gửi tới')).toBeVisible();
  await expect(page.getByTitle(`${server.url}/books/42?lang=vi`)).toBeVisible();

  // Máy chủ viết cứng đổi thành biến, hoàn tác giữ chữ gõ thêm sau đó.
  const offer = page.getByRole('button', { name: 'Thay máy chủ bằng {{shop}}' });
  await offer.click();
  await expect(address).toHaveValue('{{shop}}/books/:bookId?lang=vi');
  await expect(offer).toHaveCount(0);
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('&page=2');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(address).toHaveValue(`${server.url}/books/:bookId?lang=vi&page=2`);

  const sections = page.getByRole('tablist', { name: 'Các mục của request' });
  await sections.getByRole('tab', { name: /^Headers/ }).click();
  await page.getByRole('button', { name: /header tự thêm/ }).click();
  const added = page.getByRole('region', { name: 'App tự thêm khi gửi' });
  await added.getByRole('checkbox', { name: 'Tắt Accept-Encoding' }).click();
  await added.getByRole('button', { name: 'Ghi đè User-Agent' }).click();
  const headers = page.getByRole('table', { name: 'Headers' });
  await expect(headers.getByRole('combobox', { name: 'Giá trị, dòng 1' })).toBeFocused();
  await page.keyboard.type('nha-sach');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);
  const got = server.received[0];
  expect(got?.path).toBe('/books/42?lang=vi&page=2');
  expect(got?.headers['user-agent']).toBe('nha-sach');
  expect(got?.headers['accept-encoding']).toBeUndefined();
});
