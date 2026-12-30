import type { Locator, Page } from '@playwright/test';
import { shop } from './agentSteps';
import { expect } from './app';
import { answerInChat, conversation, field, openChat, say, test } from './chatSteps';

const boxOf = async (one: Locator) => {
  const box = await one.boundingBox();
  if (!box) throw new Error('not on screen');
  return { top: Math.round(box.y), height: Math.round(box.height) };
};

/** Everything seen on the way, frame by frame, while `act` runs. */
async function framesOf(page: Page, look: () => string, act: () => Promise<void>) {
  await page.evaluate(`
    window.framesSeen = [];
    (function next() {
      const now = (${look})();
      if (window.framesSeen.at(-1) !== now) window.framesSeen.push(now);
      window.framesTimer = requestAnimationFrame(next);
    })()`);
  await act();
  return page.evaluate<string[]>('cancelAnimationFrame(framesTimer), framesSeen');
}

test('the field grows with what is written, and stays in place from one turn to the next', async ({
  openApp,
}) => {
  const page = await openApp();
  const panel = await openChat(page);
  const input = field(panel);
  await expect(panel.getByRole('button', { name: 'Model: Small' })).toBeVisible();
  const before = await boxOf(input);
  await input.fill('word '.repeat(60));
  const grown = await boxOf(input);
  expect(grown.height).toBeGreaterThan(before.height * 1.5);
  expect(grown.top + grown.height).toBe(before.top + before.height);
  await input.fill('word '.repeat(2000));
  const most = await boxOf(input);
  expect(most.height).toBeLessThan(before.height * 6);
  await input.fill('');
  expect(await boxOf(input)).toEqual(before);

  await say(panel, 'plan Read; Write', 'say Finished.');
  await expect(conversation(panel)).toContainText('Finished.');
  await expect(panel.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
  expect(await boxOf(input)).toEqual(before);
});

test('an earlier conversation opens with nothing else shown in between', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'say Kept.');
  await expect(conversation(panel)).toContainText('Kept.');
  await panel.getByRole('button', { name: 'New chat' }).click();
  await expect(panel.getByText('What is in this workspace?')).toBeVisible();
  await panel.getByRole('button', { name: 'History', exact: true }).click();
  const row = page.getByRole('dialog', { name: 'History' }).getByRole('button').first();
  const seen = await framesOf(
    page,
    () => {
      const chat = document.querySelector('aside');
      const title = chat?.querySelector('h3')?.textContent;
      return `${title}, ${chat?.textContent?.includes('What is in this') ? 'suggestions' : ''}`;
    },
    async () => {
      await row.click();
      await expect(conversation(panel)).toContainText('Kept.');
    },
  );
  expect(seen).toEqual(['New chat, suggestions', 'say Kept., ']);
});

test('scrolling back through a long conversation shows no empty rows', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'pairs 80');
  await expect(conversation(panel)).toContainText('line 80');
  await expect(panel.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
  const empty = await conversation(panel).evaluate(async (list) => {
    let count = 0;
    while (list.scrollTop > 0) {
      list.scrollTop -= 200;
      await new Promise(requestAnimationFrame);
      // The end of the turn comes last, and has nothing to say here.
      const rows = [...list.querySelectorAll('[data-index]:not([data-index="161"])')];
      if (rows.some((row) => !row.textContent)) count++;
    }
    return count;
  });
  expect(empty).toBe(0);
  await panel.getByRole('button', { name: 'Latest' }).click();
  await expect(conversation(panel)).toBeFocused();
  await expect(conversation(panel)).toContainText('line 80');
});

test('what is unfolded at the end opens below, under the pointer', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'pairs 20', 'call find {"query":"orders"}');
  await answerInChat(panel, 'Ask before changes');
  await expect(panel.getByRole('img', { name: 'Done' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
  const row = panel.getByText('Search', { exact: true });
  const before = await boxOf(row);
  await row.click();
  await expect(panel.getByText('Result', { exact: true })).toBeAttached();
  await page.waitForTimeout(300);
  expect(await boxOf(row)).toEqual(before);
  // Folded again it is back at the end, which it follows as before.
  await row.click();
  await say(panel, 'pairs 10', 'say The end.');
  await expect(conversation(panel).getByText('The end.', { exact: true })).toBeInViewport();
});

test('a long message is folded, and shows in full when asked', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  const lines = Array.from({ length: 20 }, (_, at) => `say line ${at + 1}`);
  await say(panel, ...lines);
  await expect(panel.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
  await conversation(panel).evaluate((list) => list.scrollTo(0, 0));
  const folded = panel.getByRole('button', { name: 'Show all' });
  const card = conversation(panel).locator('[data-index="0"]');
  const before = await boxOf(card);
  await folded.click();
  expect((await boxOf(card)).height).toBeGreaterThan(before.height + 100);
  await panel.getByRole('button', { name: 'Show less' }).click();
  expect((await boxOf(card)).height).toBe(before.height);
});

for (const [look, zoom, side] of [
  ['zoomed in', 150, 340],
  ['in the narrowest panel', 100, 240],
] as const) {
  test(`${look}, a question and the field fit with nothing cut`, async ({
    openApp,
    workspace,
    server,
    bridge,
  }) => {
    const { get } = await shop(workspace, server.url);
    const settings = await bridge.call('settings.get', {});
    await bridge.call('settings.set', { settings: { ...settings, zoom } });
    await bridge.call('state.set', { key: 'size side-panel', value: side, app: true });
    const page = await openApp();
    await page.setViewportSize({ width: 1440, height: 850 });
    const panel = await openChat(page);
    const fits = async () => {
      await expect(panel.getByRole('button', { name: 'Stop', exact: true })).toBeInViewport({
        ratio: 1,
      });
      // The conversation, the question and code scroll. What holds them does not, nor sideways.
      const scrolling = await panel.evaluate((element) => {
        const input = element.querySelector('[data-chat-input]');
        const around = (one: Element) => one.contains(input) && one !== input;
        return [element, ...element.querySelectorAll('*')]
          .filter((one) => getComputedStyle(one).overflowY !== 'visible')
          .filter(
            (one) =>
              (around(one) && one.scrollHeight > one.clientHeight + 1) ||
              (one.matches('section') && one.scrollWidth > one.clientWidth + 1),
          )
          .map((one) => one.className);
      });
      expect(scrolling).toEqual([]);
    };
    await say(panel, `rename ${get} List orders`);
    await answerInChat(panel, 'Ask before changes');
    await expect(panel.getByRole('button', { name: 'Allow', exact: true })).toBeInViewport({
      ratio: 1,
    });
    await fits();
    await answerInChat(panel, 'Allow');
    await expect(panel.getByText('Changed 1 item')).toBeVisible();
    await say(panel, 'edit src/retry.js');
    for (const name of ['Reject', 'Allow', 'Always allow']) {
      await expect(panel.getByRole('button', { name, exact: true })).toBeInViewport({ ratio: 1 });
    }
    await fits();
  });
}
