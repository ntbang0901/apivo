import type { ItemTree } from '../../src/engine/api';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const METHODS = ['GET', 'POST', 'PUT', 'DELETE'];

/** 5,000 requests in 300 folders, across five collections. */
function bigCollection(number: number): ItemTree {
  const one = (id: string, doc: ItemTree['doc'], children: ItemTree[] = []): ItemTree => ({
    id: `${number}-${id}`,
    doc,
    children,
  });
  const folders = Array.from({ length: 60 }, (_, folder) => {
    const count = folder < 40 ? 17 : 16;
    const requests = Array.from({ length: count }, (_, at) =>
      one(`r${folder}-${at}`, {
        kind: 'request',
        ...blankRequest({
          name: `Lấy đơn hàng ${folder}-${at}`,
          method: METHODS[at % 4] ?? 'GET',
          url: `{{host}}/v${number}/orders/${folder}/${at}`,
        }),
      }),
    );
    return one(`f${folder}`, { kind: 'folder', ...blankFolder(`Nhóm ${folder}`) }, requests);
  });
  return one('c', { kind: 'collection', ...blankCollection(`API lớn ${number}`) }, folders);
}

test('a 5,000 request tree still filters, scrolls and expands in a blink', async ({
  openApp,
  workspace,
}) => {
  test.setTimeout(120_000);
  for (let number = 1; number <= 5; number++) {
    await workspace.call('item.insert', { tree: bigCollection(number), place: {} });
  }
  const page = await openApp();
  const tree = page.getByRole('tree');
  await page.getByRole('button', { name: 'More actions for the tree' }).click();
  await page.getByRole('menuitem', { name: 'Expand all' }).click();
  await expect(
    tree.getByRole('treeitem', { name: 'Lấy đơn hàng 0-0', exact: false }).first(),
  ).toBeVisible();

  const filter = page.getByRole('searchbox', { name: /Filter by name/ });
  await filter.click();
  // Measured in the page, from the key arriving to the next frame, when the eye sees the result.
  await filter.evaluate((input) => {
    const times: number[] = [];
    Object.assign(window, { filterTimes: times });
    const start = () => {
      const from = performance.now();
      requestAnimationFrame(() => {
        document.querySelector('[role="tree"]')?.getBoundingClientRect();
        times.push(performance.now() - from);
      });
    };
    input.addEventListener('input', start, { capture: true });
  });
  await page.keyboard.type('don hang 59-15', { delay: 30 });
  await expect(tree.getByRole('treeitem', { name: /59-15/ })).toHaveCount(5);
  const times = await page.evaluate(
    () => (window as unknown as { filterTimes: number[] }).filterTimes,
  );
  const shown = times.map((ms) => ms.toFixed(1)).join(' ');
  test.info().annotations.push({ type: 'ms mỗi phím', description: shown });
  expect(times).toHaveLength(14);
  expect(Math.max(...times), shown).toBeLessThan(50);

  const last = tree.getByRole('treeitem', { name: /59-15/ }).last();
  await expect(last).toHaveAttribute('aria-level', '3');
  await expect(last).toHaveAttribute('aria-setsize', '1');

  await filter.fill('');
  await tree.focus();
  await page.keyboard.press('End');
  await expect(tree.getByRole('treeitem', { name: /59-15/ })).toBeVisible();
});
