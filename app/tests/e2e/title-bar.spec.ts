import { expect, test } from './app';

test('every empty spot of the title bar drags the window', async ({ openApp }) => {
  const page = await openApp();
  // The same computation as Tauri's window drag snippet.
  const stuck = await page.evaluate(() => {
    const bar = document.querySelector('header[data-tauri-drag-region]') as HTMLElement;
    const box = bar.getBoundingClientRect();
    const missed: string[] = [];
    for (let x = box.left + 2; x < box.right; x += 6) {
      for (const y of [box.top + 3, box.top + box.height / 2, box.bottom - 3]) {
        let one = document.elementFromPoint(x, y);
        const target = one;
        while (one && !one.matches('button, a, input, [role=button], [tabindex="0"]')) {
          const region = one.getAttribute('data-tauri-drag-region');
          if (region === 'deep' || (region !== null && one === target)) break;
          one = one.parentElement;
        }
        if (!one) missed.push(`${x},${y}`);
      }
    }
    return missed;
  });
  expect(stuck).toEqual([]);
});
