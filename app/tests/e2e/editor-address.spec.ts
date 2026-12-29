import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('address and table move together: path segments, host to variable, added headers', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({
    kind: 'collection',
    ...blankCollection('Cửa hàng'),
    variables: [{ name: 'shop', value: server.url, description: '', secret: false, enabled: true }],
  });
  await workspace.add({ kind: 'environment', ...blankEnvironment('Try') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem sách', url: `${server.url}/books` }) },
    { parent: shop },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Xem sách/ }).dblclick();
  const address = page.getByRole('combobox', { name: 'URL' });

  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/:bookId?lang=vi');
  const params = page.getByRole('table', { name: 'Params' });
  await expect(params.getByRole('combobox', { name: 'Name, row 1' })).toHaveValue('lang');
  const paths = page.getByRole('table', { name: 'Path variables' });
  await expect(paths.getByText('No value yet, :bookId is sent as typed')).toBeAttached();

  // Clicking a segment in the address goes to its value field.
  const value = paths.getByRole('combobox', { name: 'Value, row 1' });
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
  await expect(page.getByText('Sends to')).toBeVisible();
  await expect(page.getByTitle(`${server.url}/books/42?lang=vi`)).toBeVisible();

  // A hardcoded host becomes a variable, and undo keeps what was typed after.
  const offer = page.getByRole('button', { name: 'Replace host with {{shop}}' });
  await offer.click();
  await expect(address).toHaveValue('{{shop}}/books/:bookId?lang=vi');
  await expect(offer).toHaveCount(0);
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('&page=2');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(address).toHaveValue(`${server.url}/books/:bookId?lang=vi&page=2`);

  const sections = page.getByRole('tablist', { name: 'Request sections' });
  await sections.getByRole('tab', { name: /^Headers/ }).click();
  await page.getByRole('button', { name: /auto-generated/ }).click();
  const added = page.getByRole('region', { name: 'Added by the app when sending' });
  await added.getByRole('checkbox', { name: 'Turn off Accept-Encoding' }).click();
  await added.getByRole('button', { name: 'Override User-Agent' }).click();
  const headers = page.getByRole('table', { name: 'Headers' });
  await expect(headers.getByRole('combobox', { name: 'Value, row 1' })).toBeFocused();
  await page.keyboard.type('nha-sach');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);
  const got = server.received[0];
  expect(got?.path).toBe('/books/42?lang=vi&page=2');
  expect(got?.headers['user-agent']).toBe('nha-sach');
  expect(got?.headers['accept-encoding']).toBeUndefined();
});
