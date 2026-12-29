import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

/** The value the theme being worn gives a color expression, as the browser reads it back. */
const themed = (page: Page, color: string) =>
  page.evaluate((value) => {
    const probe = document.body.appendChild(document.createElement('div'));
    probe.style.backgroundColor = value;
    const found = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return found;
  }, color);

const look = (el: Locator) =>
  el.evaluate((node) => {
    const style = getComputedStyle(node);
    const box = node.getBoundingClientRect();
    return {
      background: style.backgroundColor,
      color: style.color,
      outline: style.outlineStyle === 'none' ? '' : `${style.outlineWidth} ${style.outlineColor}`,
      border: style.borderTopColor,
      shadow: style.boxShadow,
      weight: style.fontWeight,
      size: `${box.width.toFixed(1)}x${box.height.toFixed(1)}`,
    };
  });

async function press(page: Page, el: Locator) {
  await el.hover();
  await page.mouse.down();
  const found = await look(el);
  // Releasing outside does not make a click.
  await page.mouse.move(2, 2);
  await page.mouse.up();
  return found;
}

for (const theme of ['ember-dark', 'ember-light', 'high-contrast-dark']) {
  test(`states of the request editor use the colors of theme ${theme}`, async ({
    openApp,
    workspace,
    server,
    bridge,
  }) => {
    const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
    await workspace.add(
      {
        kind: 'request',
        ...blankRequest({
          name: 'Try',
          url: `${server.url}/a`,
          params: [
            blankField({ name: 'a', value: '1' }),
            blankField({ name: 'b', enabled: false }),
          ],
        }),
      },
      { parent: shop },
    );
    await bridge.call('settings.change', { change: { theme: 'dark', fixedTheme: theme } });
    const page = await openApp();
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Try/ }).dblclick();
    await expect(page.locator(':root')).toHaveAttribute('data-theme', theme);
    const color = (value: string) => themed(page, value);
    const bar = page.getByRole('tablist', { name: 'Request sections' });

    // The section row: hover, press, selected, selected and hovered; text does not get bolder so width stays.
    const other = bar.getByRole('tab', { name: /^Body/ });
    const rest = await look(other);
    await other.hover();
    const hovered = await look(other);
    expect(hovered.background).toBe(await color('var(--hover)'));
    const pressed = await press(page, other);
    expect(pressed.background).toBe(await color('var(--selected)'));
    const chosen = bar.getByRole('tab', { name: /^Params/ });
    // Pressing already moved focus to Body, so select Params again.
    await chosen.click();
    await page.mouse.move(2, 2);
    const selected = await look(chosen);
    expect(selected.background).toBe(
      await color('color-mix(in srgb, var(--hover) 67%, var(--surface))'),
    );
    await chosen.hover();
    expect((await look(chosen)).background).toBe(await color('var(--selected)'));
    await other.click();
    const now = await look(other);
    expect([now.weight, now.size]).toEqual([rest.weight, rest.size]);
    await chosen.click();

    // The address box: a 1 px highlight border while typing; the method box has its own border and the box
    // does not light with it.
    const box = page.locator('[data-address]');
    const address = page.getByRole('combobox', { name: 'URL' });
    const idle = await look(box);
    await address.click();
    const typing = await look(box);
    expect(typing.border).toBe(await color('var(--highlight)'));
    expect(typing.size).toBe(idle.size);
    const method = page.getByRole('button', { name: /^Method/ });
    await method.hover();
    expect((await look(method)).background).toBe(await color('var(--hover)'));
    expect((await press(page, method)).background).toBe(await color('var(--selected)'));
    // A slow press leaves the menu open over the address field. An Escape sent before the menu has
    // taken the keyboard is lost, so send it until the menu is gone.
    await expect(async () => {
      await page.keyboard.press('Escape');
      await expect(page.getByRole('menu')).toHaveCount(0, { timeout: 500 });
    }).toPass();
    await address.click();
    await page.keyboard.press('Shift+Tab');
    await expect(method).toBeFocused();
    expect((await look(method)).outline).toBe(`2px ${await color('var(--highlight)')}`);
    expect((await look(box)).border).toBe(idle.border);

    // The Cancel button is exactly as wide as Send plus the arrow.
    const send = page.getByRole('button', { name: 'Send', exact: true });
    const more = page.getByRole('button', { name: 'Other ways to send' });
    const wide =
      ((await send.boundingBox())?.width ?? 0) + ((await more.boundingBox())?.width ?? 0);
    await address.fill(`${server.url}/slow?ms=5000`);
    await address.press('Enter');
    const cancel = page.getByRole('button', { name: /^Cancel(?! request)/ });
    await expect(cancel).toBeVisible();
    expect((await cancel.boundingBox())?.width).toBeCloseTo(wide, 0);
    await cancel.click();

    // The table: hovered row, field being typed, disabled row, buttons showing only on hover or within the
    // row.
    const table = page.getByRole('table', { name: 'Params' });
    const name = table.getByRole('combobox', { name: 'Name, row 1' });
    const row = table.locator('[data-row="0"]');
    const remove = row.getByRole('button', { name: /^Delete/ });
    await page.mouse.move(2, 2);
    await expect(remove).toHaveCSS('opacity', '0');
    await row.hover();
    expect((await look(row)).background).toBe(
      await color('color-mix(in srgb, var(--hover) 33%, var(--surface))'),
    );
    await expect(remove).toHaveCSS('opacity', '1');
    await page.mouse.move(2, 2);
    const cell = row.locator('[role="cell"]:has([aria-label="Name, row 1"])');
    const before = await name.boundingBox();
    await name.click();
    expect((await look(cell)).shadow).toContain(await color('var(--highlight)'));
    expect((await look(cell)).background).toBe(await color('var(--surface)'));
    expect(await name.boundingBox()).toEqual(before);
    await page.mouse.move(2, 2);
    await expect(remove).toHaveCSS('opacity', '1');

    // The column divider moves by key, has a ring, and double click restores the width.
    const resizer = table.getByRole('separator', { name: 'Width of column Key' });
    const column = table.getByRole('columnheader', { name: /^Key/ });
    const width = async () => (await column.boundingBox())?.width ?? 0;
    const start = await width();
    await resizer.focus();
    await page.keyboard.press('ArrowRight');
    await expect.poll(width).toBeGreaterThan(start + 10);
    expect((await look(resizer)).outline).toContain('2px');
    await resizer.dblclick();
    await expect.poll(width).toBeCloseTo(start, 0);
  });
}

test('variables in the address bar: hover dims then opens the card, missing values are colored as errors, Tab reaches them', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({
    kind: 'collection',
    ...blankCollection('Cửa hàng'),
    variables: [
      { name: 'host', value: 'https://a.test', description: '', secret: false, enabled: true },
    ],
  });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Try', url: '{{host}}/{{thieu}}/sach' }) },
    { parent: shop },
  );
  const page = await openApp();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Try/ }).dblclick();
  const box = page.locator('[data-address]');
  const known = box.locator('[data-variable="host"]');
  const missing = box.locator('[data-variable="thieu"]');
  await expect(missing).toHaveCSS('background-color', await themed(page, 'var(--error-soft)'));

  await expect(known).toHaveCSS('opacity', '1');
  const at = await known.boundingBox();
  await page.mouse.move((at?.x ?? 0) + 8, (at?.y ?? 0) + 4);
  await expect(known).toHaveCSS('opacity', '0.7');
  await expect(page.getByRole('dialog', { name: 'Variable host' })).toBeVisible();
  await page.mouse.move(2, 2);
  await expect(known).toHaveCSS('opacity', '1');
  await page.keyboard.press('Escape');

  const address = page.getByRole('combobox', { name: 'URL' });
  await address.click();
  await page.keyboard.press('Alt+Tab');
  const stop = page.getByRole('button', { name: 'Open variable host' });
  await expect(stop).toBeFocused();
  // The ring is exactly on the variable's text.
  const [ring, chip] = [await stop.boundingBox(), await known.boundingBox()];
  expect(Math.abs((ring?.x ?? 0) - (chip?.x ?? 99))).toBeLessThan(2);
  expect(Math.abs((ring?.width ?? 0) - (chip?.width ?? 99))).toBeLessThan(2);
  await expect(stop).toHaveCSS('outline-style', 'solid');
  await page.keyboard.press('Enter');
  const card = page.getByRole('dialog', { name: 'Variable host' });
  await expect(card.getByRole('textbox')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(stop).toBeFocused();
});
