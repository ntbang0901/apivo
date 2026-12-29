import { expect, test } from './app';

const BODY = '{\n  "name": "name one",\n  "Name": "two",\n  "list": ["name"]\n}';

test('find and replace in the body by keyboard, filtering field names, undone in one step', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Body content' });
  await body.click();
  await body.fill(BODY);
  await page.keyboard.press('Meta+ArrowUp');

  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search');
  const input = find.getByRole('textbox', { name: 'Find', exact: true });
  await expect(input).toBeFocused();
  await page.keyboard.type('name');
  await expect(find.getByRole('status')).toHaveText('1/4');
  await page.keyboard.press('Enter');
  await expect(find.getByRole('status')).toHaveText('2/4');
  await page.keyboard.press('Shift+Enter');
  await expect(find.getByRole('status')).toHaveText('1/4');
  await page.keyboard.press('Meta+Alt+c');
  await expect(find.getByRole('status')).toHaveText('1/3');
  await page.keyboard.press('Meta+Alt+c');

  await page.keyboard.press('Meta+Alt+f');
  await find.getByRole('radio', { name: 'Keys' }).click();
  await expect(find.getByRole('status')).toHaveText('1/2');
  await find.getByRole('textbox', { name: 'Replace with' }).fill('ten');
  await find.getByRole('button', { name: 'Preserve case' }).click();
  await find.getByRole('button', { name: 'Replace all' }).click();
  await expect(find.getByRole('status')).toHaveText('Replaced 2');
  await expect(body).toContainText('"ten": "name one"');
  await expect(body).toContainText('"Ten": "two"');

  await page.keyboard.press('Escape');
  await expect(find).toHaveCount(0);
  await expect(body).toBeFocused();
  await page.keyboard.press('Meta+z');
  await expect(body).toContainText('"name": "name one"');
  await expect(body).toContainText('"Name": "two"');

  // A badly written expression says why instead of finding nothing.
  await page.keyboard.press('Meta+f');
  await input.fill('na(');
  await page.keyboard.press('Meta+Alt+r');
  await expect(find.getByRole('status')).toHaveText('Invalid expression');
});

test("the response uses the same find box: the body's search text, field names only, select all, no replace box", async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  const address = page.getByRole('combobox', { name: 'URL' });
  await address.fill(`${server.url}/echo`);
  await page.getByRole('button', { name: /^Method/ }).click();
  await page.getByRole('menuitemradio', { name: 'POST' }).click();
  await page.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Body content' });
  await body.fill('{"{{sach}}": "sach", "kho": "sach"}');
  await body.click();
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('sach');
  // The current match inside a `{{variable}}`: the text must stay readable, not covered by the variable's
  // background.
  const inside = body.locator(
    '.cm-searchMatch-selected [data-variable], [data-variable] .cm-searchMatch-selected',
  );
  await expect(inside.first()).toBeVisible();
  const [ink, ground] = await inside.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return [style.color, style.backgroundColor];
  });
  expect(ink).not.toBe(ground);
  expect(ground).toBe('rgb(255, 212, 59)');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Enter');

  const response = page.getByRole('region', { name: 'Response body' });
  await expect(response).toContainText('kho');
  await response.locator('.cm-content').click();
  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search', { name: 'Search the body' });
  // The text just searched in the request is still there.
  await expect(find.getByRole('textbox', { name: 'Text to find' })).toBeFocused();
  await expect(find.getByRole('textbox', { name: 'Text to find' })).toHaveValue('sach');
  const status = find.getByRole('status');
  await expect(status).toHaveText(/^1\/\d+$/);
  const total = Number((await status.textContent())?.split('/')[1]);

  await find.getByRole('button', { name: 'More find options' }).click();
  await expect(find.getByRole('textbox', { name: 'Replace with' })).toHaveCount(0);
  await find.getByRole('radio', { name: 'Keys' }).click();
  await expect(status).not.toHaveText(new RegExp(`/${total}$`));
  await find.getByRole('radio', { name: 'Everything' }).click();
  await expect(status).toHaveText(new RegExp(`/${total}$`));
  await find.getByRole('button', { name: 'Select all' }).click();
  await expect(response.locator('.cm-selectionBackground')).toHaveCount(total);
  await expect(response.locator('.cm-ruler i').first()).toBeAttached();

  await find.getByRole('textbox', { name: 'Text to find' }).fill('sa(');
  await find.getByRole('button', { name: 'Regular expression' }).click();
  await expect(status).toHaveText('Invalid expression');
  await page.keyboard.press('Escape');
  await expect(find).toHaveCount(0);
});
