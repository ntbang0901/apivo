import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

/** A waiting sign may only appear once the work has taken longer than this. */
const BEFORE = 200;

interface Sighting {
  what: string;
  at: number;
}

interface Watched {
  waited: Sighting[];
  /** When Enter was last pressed, and when the result of that press appeared. 0 means not yet. */
  sent: number;
  done: number;
}

/** Records when each waiting sign becomes visible to the user, checked on every frame. */
async function watchWaiting(page: Page) {
  await page.addInitScript(() => {
    const seen = new WeakSet<Element>();
    const state = window as unknown as Watched;
    Object.assign(state, { waited: [], sent: 0, done: 0 });
    addEventListener(
      'keydown',
      (event) => {
        if (event.key === 'Enter') Object.assign(state, { sent: performance.now(), done: 0 });
      },
      true,
    );
    const look = () => {
      for (const one of document.querySelectorAll<HTMLElement>('[data-waiting], #boot')) {
        if (seen.has(one) || !one.checkVisibility({ visibilityProperty: true })) continue;
        seen.add(one);
        state.waited.push({ what: one.dataset.waiting ?? one.id, at: performance.now() });
      }
      if (state.sent && !state.done && document.body?.textContent?.includes('200 OK')) {
        state.done = performance.now();
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  return () =>
    page.evaluate(() => {
      const { waited, sent, done } = window as unknown as Watched;
      return { waited, sent, done };
    });
}

/**
 * The signs shown at the wrong time: before the work started at `start` had run long enough, or after
 * it ended at `end`. A busy machine really is slow, so whether a sign appeared at all does not count.
 */
const mistimed = (waited: Sighting[], start: number, end: number) =>
  waited.filter(({ what, at }) => what !== 'bar' && (at - start < BEFORE || (end > 0 && at > end)));

test('work done under 200 ms only shows the progress line, long work adds Cancel and the time', async ({
  openApp,
  page,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const watched = await watchWaiting(page);
  await openApp();
  const ready = await page.evaluate(() => performance.now());
  const opening = (await watched()).waited;
  expect(mistimed(opening, 0, ready)).toEqual([]);

  await page.keyboard.press('Meta+t');
  // Slow enough to expose a sign shown at once, fast enough that no sign may appear.
  await page.keyboard.type(`${server.url}/slow?ms=100`);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await page.waitForTimeout(400);
  const { waited, sent, done } = await watched();
  const sending = waited.slice(opening.length);
  expect(done).toBeGreaterThan(sent);
  expect(mistimed(sending, sent, done)).toEqual([]);
  expect(sending.filter(({ what }) => what === 'bar')).toHaveLength(1);

  await page.getByRole('combobox', { name: 'URL' }).fill(`${server.url}/slow?ms=1500`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  // The old response stays while waiting, with the Cancel button and the running time.
  await expect(page.getByRole('button', { name: /^Cancel(?! request)/ })).toContainText(' s');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
});

test('with reduced motion you can still tell it is waiting, with nothing looping', async ({
  openApp,
  page,
  server,
}) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/slow?ms=3000`);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('status').filter({ hasText: 'Sent' })).toBeVisible();
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  const endless = await page.evaluate(
    () =>
      document
        .getAnimations()
        .filter((one) => one.effect?.getComputedTiming().iterations === Number.POSITIVE_INFINITY)
        .length,
  );
  expect(endless).toBe(0);
});
