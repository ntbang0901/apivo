import { mkdir, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { conversation, fakeAgentBridge } from './chatSteps';
import { NEW, OLD } from './specSteps';

const OLDER =
  "  /older:\n    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }\n";

/** A linked collection with one place to decide, three changes and one new operation. */
async function changedShop(workspace: TestWorkspace): Promise<string> {
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const plan = await workspace.call('import.read', {
    id: 'run',
    sources: [{ type: 'path', path: file }],
  });
  await workspace.call('import.apply', {
    id: 'run',
    choices: [
      {
        file: plan.files[0]?.id ?? '',
        collections: ['add'],
        environments: [],
        requests: false,
        globals: 'skip',
      },
    ],
  });
  const { nodes } = await workspace.call('workspace.tree', {});
  const id = Object.values(nodes).find((node) => node?.name === 'Old thing')?.id ?? '';
  const { doc } = await workspace.call('item.read', { id });
  await workspace.call('item.save', { id, doc: { ...doc, url: '{{baseUrl}}/mine' } as never });
  await writeFile(file, `${NEW}${OLDER}`);
  return file;
}

async function compare(page: Page, name = /Shop/) {
  await page.getByRole('treeitem', { name }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Compare with specification…' }).click();
  return page.getByRole('dialog', { name: 'Differences with the specification' });
}

test('choosing moves nothing under the pointer', async ({ openApp, workspace }) => {
  await changedShop(workspace);
  const page = await openApp();
  const shown = await compare(page);
  const preview = shown.getByRole('region', { name: 'Compare versions' });
  await expect(preview).toBeVisible();
  const places = async () => ({
    preview: await preview.boundingBox(),
    cancel: await shown.getByRole('button', { name: 'Cancel' }).boundingBox(),
    apply: await shown.getByRole('button', { name: /^Apply/ }).boundingBox(),
  });
  // The colors of the differences arrive a moment after the text, and settle its height.
  let last = '';
  await expect
    .poll(async () => {
      const [before, now] = [last, JSON.stringify(await places())];
      last = now;
      return before === now;
    })
    .toBe(true);
  const before = await places();
  const drawn = await preview.locator('.cm-editor').first().elementHandle();
  await shown.getByRole('radio', { name: 'Keep mine' }).click();
  expect(await places()).toEqual(before);
  await shown.getByRole('radio', { name: 'Use the specification' }).click();
  await expect(shown.getByRole('button', { name: 'Apply 5 changes' })).toBeVisible();
  expect(await places()).toEqual(before);
  await shown.getByRole('checkbox', { name: 'Take Add a pet' }).click();
  expect(await places()).toEqual(before);
  expect(await drawn?.evaluate((node) => node.isConnected)).toBe(true);
});

test('rows are ticked by keyboard, one or a whole group', async ({ openApp, workspace }) => {
  await changedShop(workspace);
  const page = await openApp();
  const shown = await compare(page);
  const rows = shown.locator('[data-change]');
  await expect(rows.first()).toBeFocused();
  // A decision has no tick to take away.
  await page.keyboard.press('Space');
  await expect(shown.getByRole('button', { name: 'Apply 4 changes' })).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await expect(rows.nth(1)).toBeFocused();
  await page.keyboard.press('Space');
  const group = shown.getByRole('checkbox', { name: 'Take all: Changed' });
  await expect(group).toHaveAttribute('aria-checked', 'mixed');
  await expect(shown.getByRole('button', { name: 'Apply 3 changes' })).toBeVisible();
  await page.keyboard.press('End');
  await expect(rows.last()).toBeFocused();
  await page.keyboard.press('Home');
  await expect(rows.first()).toBeFocused();
  await expect(shown.getByRole('button', { name: /Needs a decision/ })).toBeInViewport({
    ratio: 1,
  });

  await group.click();
  await expect(group).toBeChecked();
  await group.click();
  await expect(shown.getByRole('button', { name: 'Apply 1 change' })).toBeVisible();
  await shown.getByRole('button', { name: /List owners/ }).click();
  await shown.getByRole('checkbox', { name: "Don't offer it again" }).click();
  await expect(shown.getByRole('button', { name: /List owners/ })).toContainText(
    "Won't be offered again",
  );
  await expect(shown.getByRole('button', { name: 'Leave these out' })).toBeVisible();
});

test('comparing what has no link asks for one, and a match keeps its place', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', name: 'Hand made' } as never);
  for (const name of ['Mine', 'Second']) {
    const request = blankRequest({ name, url: 'https://elsewhere.test/v9/shop/pets' });
    await workspace.add({ kind: 'request', ...request }, { parent: collection });
  }
  await writeFile(join(workspace.path, 'api.yaml'), OLD);
  const page = await openApp();
  const shown = await compare(page, /Hand made/);
  const link = page.getByRole('dialog', { name: 'Link to specification' });
  const source = link.getByRole('textbox', { name: 'File or URL' });
  await source.fill('nowhere.yaml');
  await link.getByRole('button', { name: 'Link', exact: true }).click();
  await expect(link.getByText(/There is no file at nowhere.yaml/)).toBeVisible();
  await expect(source).toBeFocused();
  await source.fill('api.yaml');
  await page.keyboard.press('Enter');

  await shown.getByRole('button', { name: /List pets.*Choose a match/ }).click();
  await shown.getByRole('button', { name: 'Use this request' }).click();
  await expect(shown.getByRole('region', { name: 'Mine', exact: true })).toBeVisible();
  await expect(shown.locator('[data-change][aria-current="true"]')).toBeFocused();
});

test('a file that went missing can be tried again or replaced', async ({ openApp, workspace }) => {
  const file = await changedShop(workspace);
  await rm(file);
  const page = await openApp();
  const shown = await compare(page);
  const again = shown.getByRole('button', { name: 'Try again' });
  await expect(shown.getByText("Couldn't compare with the specification")).toBeVisible();
  await expect(again).toBeFocused();
  await again.click();
  await expect(again).toBeFocused();
  await shown.getByRole('button', { name: 'Choose a specification…' }).click();
  const link = page.getByRole('dialog', { name: 'Link to specification' });
  await expect(link.getByRole('textbox', { name: 'File or URL' })).toHaveValue('api.yaml');
  await page.keyboard.press('Escape');

  await compare(page);
  await expect(again).toBeFocused();
  await writeFile(file, NEW);
  await page.keyboard.press('Enter');
  await expect(shown.getByRole('button', { name: /List owners/ })).toBeVisible();
});

test('the notice of a change stays still while the specification is looked at again', async ({
  openApp,
  workspace,
}) => {
  await changedShop(workspace);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).first().dblclick();
  const notice = page.getByText('The specification changed.');
  await expect(notice).toBeVisible();
  const drawn = await notice.elementHandle();
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await page.waitForTimeout(500);
  expect(await drawn?.evaluate((node) => node.isConnected)).toBe(true);
});

const asking = test.extend({ bridge: fakeAgentBridge });

asking(
  'what was chosen is still there after asking an agent',
  async ({ openApp, workspace, bridge }) => {
    await changedShop(workspace);
    const home = join(bridge.folder, 'data/agents/work', workspace.id);
    await mkdir(home, { recursive: true });
    const replies = [{ to: 'both changed', steps: ['say Keep yours.'] }];
    await writeFile(join(home, 'fake-agent.json'), JSON.stringify({ replies }));
    const page = await openApp();
    const shown = await compare(page);
    await shown.getByRole('checkbox', { name: 'Take Add a pet' }).click();
    await shown.getByRole('radio', { name: 'Use the specification' }).click();
    await shown.getByRole('button', { name: 'Ask AI' }).click();
    const panel = page.getByRole('complementary', { name: 'AI chat' });
    await expect(conversation(panel)).toContainText('Keep yours.');
    await panel.getByRole('button', { name: 'Back to the differences' }).click();
    await expect(shown.getByRole('region', { name: 'Old thing' })).toBeVisible();
    await expect(shown.getByRole('radio', { name: 'Use the specification' })).toBeChecked();
    await expect(shown.getByRole('checkbox', { name: 'Take Add a pet' })).not.toBeChecked();
    await expect(shown.getByRole('button', { name: 'Apply 4 changes' })).toBeVisible();
  },
);
