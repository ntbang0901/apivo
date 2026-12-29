import { expect, test } from './app';

test('typing JSON: auto close, errors once left, one-click fix, format, undo after switching sections', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/echo`);
  await page.getByRole('button', { name: /^Method/ }).click();
  await page.getByRole('menuitemradio', { name: 'POST' }).click();
  const sections = page.getByRole('tablist', { name: 'Request sections' });
  await sections.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Body content' });
  const lines = body.locator('.cm-line');
  await expect(page.getByRole('button', { name: 'Format' })).toBeDisabled();

  await body.click();
  // Brackets and quotes close themselves, and Enter between brackets opens a block.
  await page.keyboard.type('{');
  await page.keyboard.press('Enter');
  await page.keyboard.type('"a": 1');
  await page.keyboard.press('Enter');
  await page.keyboard.type('"b": "bưởi');
  await expect(lines).toHaveText(['{', '  "a": 1', '  "b": "bưởi"', '}']);
  // With the cursor still on the line being typed, the line above missing a comma is reported, since it was
  // left.
  await expect(page.getByText('Line 2: A comma is missing')).toBeVisible();
  await page.getByRole('button', { name: 'Fix it' }).click();
  await expect(lines.nth(1)).toHaveText('  "a": 1,');
  await expect(page.getByText(/Line 2:/)).toHaveCount(0);

  // Mod+Enter sends, inserting no line.
  const before = server.received.length;
  await body.click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(before + 1);
  await expect(lines).toHaveCount(4);

  await body.fill('{"a":1,"b":{{n}}}');
  await page.getByRole('button', { name: 'Format' }).click();
  await expect(lines).toHaveCount(4);
  await sections.getByRole('tab', { name: 'Params' }).click();
  await sections.getByRole('tab', { name: 'Body' }).click();
  await body.click();
  await page.keyboard.press('Meta+z');
  await expect(lines).toHaveText(['{"a":1,"b":{{n}}}']);
});
