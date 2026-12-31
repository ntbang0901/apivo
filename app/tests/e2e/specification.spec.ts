import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { answerInChat, conversation, fakeAgentBridge, openChat, say } from './chatSteps';

const OLD = `openapi: 3.0.3
info: { title: Shop }
servers: [{ url: 'https://shop.test' }]
paths:
  /pets:
    get:
      summary: List pets
      operationId: listPets
      parameters: [{ name: limit, in: query, schema: { type: integer, example: 10 } }]
      responses: { '200': { description: ok } }
    post:
      summary: Add a pet
      operationId: addPet
      requestBody:
        content:
          application/json:
            schema: { type: object, properties: { name: { type: string, example: Tom } } }
      responses: { '201': { description: ok } }
  /pets/{petId}:
    get:
      summary: Read a pet
      operationId: getPet
      parameters: [{ name: petId, in: path, required: true, schema: { type: string } }]
      responses: { '200': { description: ok } }
  /old:
    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }
`;

const NEW = OLD.replace(
  'example: 10 } }]',
  'example: 10 } }, { name: sort, in: query, schema: { type: string, example: name } }]',
)
  .replace('example: Tom } } }', 'example: Tom }, age: { type: integer, example: 3 } } }')
  .replace('{petId}', '{id}')
  .replace('name: petId', 'name: id')
  .replace(
    "  /old:\n    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }\n",
    "  /owners:\n    get: { summary: List owners, operationId: listOwners, responses: { '200': { description: ok } } }\n",
  );

async function importSpec(page: Page, source: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  if (source.startsWith('http')) {
    await page.getByRole('textbox', { name: /paste a cURL/ }).fill(source);
    await page.keyboard.press('Enter');
  } else {
    await page.getByRole('button', { name: 'Choose files', exact: true }).click();
    await page.getByRole('textbox', { name: 'Full path' }).fill(source);
    await page.keyboard.press('Enter');
  }
  const preview = page.getByRole('dialog', { name: 'Preview import' });
  await preview.getByRole('button', { name: /^Import 1 collection/ }).click();
  await expect(preview).toBeHidden();
}

async function idOf(workspace: TestWorkspace, name: string): Promise<string> {
  const { nodes } = await workspace.call('workspace.tree', {});
  const found = Object.values(nodes).find((node) => node?.name === name);
  if (!found) throw new Error(`no item ${name}`);
  return found.id;
}

async function docOf(workspace: TestWorkspace, name: string) {
  const id = await idOf(workspace, name);
  const { doc } = await workspace.call('item.read', { id });
  return { id, doc: doc as unknown as Record<string, unknown> };
}

async function change(
  workspace: TestWorkspace,
  name: string,
  edit: Record<string, unknown>,
): Promise<void> {
  const { id, doc } = await docOf(workspace, name);
  await workspace.call('item.save', { id, doc: { ...doc, ...edit } as never });
}

const collectionMenu = async (page: Page, item: string) => {
  await page
    .getByRole('treeitem', { name: /Shop|Hand made/ })
    .first()
    .click({ button: 'right' });
  await page.getByRole('menuitem', { name: item }).click();
};

const dialog = (page: Page) =>
  page.getByRole('dialog', { name: 'Differences with the specification' });

test('take a newer specification and keep what was written by hand', async ({
  openApp,
  workspace,
}) => {
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const page = await openApp();
  await importSpec(page, file);
  await change(workspace, 'List pets', {
    scripts: { afterResponse: "pm.test('mine', () => {})" },
    headers: [{ name: 'X-Mine', value: '1' }],
  });
  const add = (await docOf(workspace, 'Add a pet')).doc.body as { kind: string; text: string };
  await change(workspace, 'Add a pet', {
    body: { ...add, text: add.text.replace('Tom', 'Jerry') },
  });
  await writeFile(file, NEW);

  await page.getByRole('treeitem', { name: /Shop/ }).first().click();
  await expect(page.getByText('The specification changed.')).toBeVisible();
  await page.getByRole('button', { name: 'Review' }).click();
  const shown = dialog(page);
  await expect(shown.getByRole('button', { name: /Changed/ })).toBeVisible();
  await expect(shown.getByRole('button', { name: /List pets/ })).toContainText('1 parameter added');
  await expect(shown.getByRole('button', { name: /Old thing/ })).toContainText(
    'Not in the specification',
  );
  await shown.getByRole('button', { name: 'Apply 4 changes' }).click();
  await expect(shown).toBeHidden();
  await expect(page.getByText('Updated 4 requests')).toBeVisible();
  await expect(page.getByText('The specification changed.')).toBeHidden();

  const list = (await docOf(workspace, 'List pets')).doc;
  expect(JSON.stringify(list.scripts)).toContain('mine');
  expect(JSON.stringify(list.headers)).toContain('X-Mine');
  expect(JSON.stringify(list.params)).toContain('sort');
  const body = (await docOf(workspace, 'Add a pet')).doc.body as { text: string };
  expect(body.text).toContain('Jerry');
  expect(body.text).toContain('age');
  await idOf(workspace, 'Old thing');

  await collectionMenu(page, 'Compare with specification…');
  await expect(dialog(page).getByRole('button', { name: /Old thing/ })).toBeVisible();
  await dialog(page).getByRole('button', { name: 'Done' }).click();
  await expect(dialog(page)).toBeHidden();
});

test('undo puts the collection back', async ({ openApp, workspace }) => {
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const page = await openApp();
  await importSpec(page, file);
  await writeFile(file, NEW);
  const before = (await docOf(workspace, 'List pets')).doc;

  await collectionMenu(page, 'Compare with specification…');
  await dialog(page).getByRole('button', { name: 'Apply 4 changes' }).click();
  const told = page.getByRole('dialog', { name: 'Updated 4 requests' });
  await told.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByText('The update was undone')).toBeVisible();
  expect((await docOf(workspace, 'List pets')).doc).toEqual(before);
  await expect(idOf(workspace, 'List owners')).rejects.toThrow();
});

test('a place both sides changed is kept once and asked again only when it moves again', async ({
  openApp,
  workspace,
}) => {
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const page = await openApp();
  await importSpec(page, file);
  await change(workspace, 'Old thing', { url: '{{baseUrl}}/mine' });
  await writeFile(file, OLD.replace('  /old:', '  /older:'));

  await collectionMenu(page, 'Compare with specification…');
  const shown = dialog(page);
  await expect(shown.getByText('You and the specification both changed this.')).toBeVisible();
  await expect(shown.getByRole('radio', { name: 'Keep mine' })).toBeChecked();
  await shown.getByRole('button', { name: 'Keep my versions' }).click();
  await expect(page.getByText('Your versions are kept')).toBeVisible();
  expect((await docOf(workspace, 'Old thing')).doc.url).toBe('{{baseUrl}}/mine');

  await collectionMenu(page, 'Compare with specification…');
  await expect(dialog(page).getByText('The collection matches the specification.')).toBeVisible();
  await dialog(page).getByRole('button', { name: 'Done' }).click();

  await writeFile(file, OLD.replace('  /old:', '  /oldest:'));
  await collectionMenu(page, 'Compare with specification…');
  await dialog(page).getByRole('radio', { name: 'Use the specification' }).click();
  await dialog(page).getByRole('button', { name: 'Apply 1 change' }).click();
  await expect(page.getByText('Updated 1 request')).toBeVisible();
  expect((await docOf(workspace, 'Old thing')).doc.url).toContain('/oldest');
});

test('link a collection made by hand and match a request by hand', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', name: 'Hand made' } as never);
  const request = blankRequest({ name: 'Mine', url: 'https://elsewhere.test/v9/shop/pets' });
  await workspace.add({ kind: 'request', ...request }, { parent: collection });
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const page = await openApp();

  await collectionMenu(page, 'Link to specification…');
  const link = page.getByRole('dialog', { name: 'Link to specification' });
  await link.getByRole('textbox', { name: 'File or URL' }).fill('api.yaml');
  await link.getByRole('button', { name: 'Link', exact: true }).click();
  const shown = dialog(page);
  await shown.getByRole('button', { name: /List pets.*Choose a match/ }).click();
  await shown.getByRole('button', { name: 'Use this request' }).click();
  await expect(shown.getByRole('button', { name: /Choose a match/ })).toHaveCount(0);
  await shown.getByRole('button', { name: /^Apply/ }).click();
  await expect(shown).toBeHidden();
  const mine = (await docOf(workspace, 'Mine')).doc;
  expect(mine.url).toBe('https://elsewhere.test/v9/shop/pets');
  expect(mine.spec).toBeTruthy();
});

test('an address is read only when asked, and says why when it cannot be', async ({
  openApp,
  server,
}) => {
  server.files.set('/api.yaml', OLD);
  const page = await openApp();
  await importSpec(page, `${server.url}/api.yaml`);
  server.received.length = 0;
  await page.reload();
  await page.getByRole('treeitem', { name: /Shop/ }).first().click();
  await page.getByRole('tab', { name: 'Specification' }).click();
  await expect(page.getByText(`${server.url}/api.yaml`)).toBeVisible();
  expect(server.received).toHaveLength(0);

  server.files.set('/api.yaml', NEW);
  await page.getByRole('button', { name: 'Compare…' }).click();
  await expect(dialog(page).getByRole('button', { name: /List owners/ })).toBeVisible();
  expect(server.received.map((one) => one.path)).toEqual(['/api.yaml']);
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();

  server.files.delete('/api.yaml');
  await page.getByRole('button', { name: 'Compare…' }).click();
  await expect(dialog(page).getByText(/404/)).toBeVisible();
});

test('importing the same specification again offers to update instead', async ({
  openApp,
  workspace,
}) => {
  const file = join(workspace.path, 'api.yaml');
  await writeFile(file, OLD);
  const page = await openApp();
  await importSpec(page, file);
  await change(workspace, 'List pets', { headers: [{ name: 'X-Mine', value: '1' }] });
  await writeFile(file, NEW);

  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
  await page.getByRole('textbox', { name: 'Full path' }).fill(file);
  await page.keyboard.press('Enter');
  const preview = page.getByRole('dialog', { name: 'Preview import' });
  await expect(preview.getByRole('radio', { name: 'Update and keep my edits' })).toBeChecked();
  await preview.getByRole('button', { name: 'Review the differences' }).click();
  await dialog(page).getByRole('button', { name: 'Apply 4 changes' }).click();
  await expect(page.getByText('Updated 4 requests')).toBeVisible();

  const { nodes } = await workspace.call('workspace.tree', {});
  const shops = Object.values(nodes).filter((node) => node?.name === 'Shop');
  expect(shops).toHaveLength(1);
  expect(JSON.stringify((await docOf(workspace, 'List pets')).doc.headers)).toContain('X-Mine');
});

const asking = test.extend({ bridge: fakeAgentBridge });

/** How agents of this workspace answer what they are told. */
async function agentAnswers(folder: string, workspace: string, to: string, steps: string[]) {
  const home = join(folder, 'data/agents/work', workspace);
  await mkdir(home, { recursive: true });
  await writeFile(join(home, 'fake-agent.json'), JSON.stringify({ replies: [{ to, steps }] }));
}

asking(
  'an agent updates the collection, asks first, and the turn can be undone',
  async ({ openApp, workspace, bridge }) => {
    const file = join(workspace.path, 'api.yaml');
    await writeFile(file, OLD);
    const page = await openApp();
    await importSpec(page, file);
    await writeFile(file, NEW);
    const before = (await docOf(workspace, 'List pets')).doc;
    const collection = await idOf(workspace, 'Shop');
    await agentAnswers(bridge.folder, workspace.id, 'update the shop', [
      `call compare_spec {"collection":"${collection}"}`,
      'call apply_spec {"comparison":"$comparison"}',
      'say Updated.',
    ]);

    const panel = await openChat(page);
    await say(panel, 'update the shop');
    await answerInChat(panel, 'Ask before changes');
    const question = panel.getByRole('region', { name: /wants to/ });
    await expect(question).toContainText('List owners');
    await answerInChat(panel, 'Allow');
    await expect(conversation(panel)).toContainText('Updated.');
    await idOf(workspace, 'List owners');
    await panel.getByRole('button', { name: 'Undo turn' }).click();
    await expect(panel.getByText('Undone', { exact: true })).toBeVisible();
    expect((await docOf(workspace, 'List pets')).doc).toEqual(before);
    await expect(idOf(workspace, 'List owners')).rejects.toThrow();
  },
);

asking(
  'a decision can be put to an agent, and the dialog reopens where it was',
  async ({ openApp, workspace, bridge }) => {
    const file = join(workspace.path, 'api.yaml');
    await writeFile(file, OLD);
    const page = await openApp();
    await importSpec(page, file);
    await change(workspace, 'Old thing', { url: '{{baseUrl}}/mine' });
    await writeFile(
      file,
      NEW.replace('operationId: listOwners', 'operationId: owners').concat(
        "  /older:\n    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }\n",
      ),
    );
    const collection = await idOf(workspace, 'Shop');
    await agentAnswers(bridge.folder, workspace.id, 'both changed', [
      `call compare_spec {"collection":"${collection}","comparison":"$comparison","item":1}`,
      'say Keep yours.',
    ]);

    await collectionMenu(page, 'Compare with specification…');
    const shown = dialog(page);
    await shown.getByRole('button', { name: /Old thing/ }).click();
    await shown.getByRole('button', { name: 'Ask AI' }).click();
    await expect(shown).toBeHidden();
    const panel = page.getByRole('complementary', { name: 'AI chat' });
    await answerInChat(panel, 'Ask before changes');
    await expect(conversation(panel)).toContainText('Keep yours.');
    await expect(conversation(panel).getByRole('img', { name: 'Done' })).toBeVisible();
    await panel.getByRole('button', { name: 'Back to the differences' }).click();
    await expect(shown.getByRole('region', { name: 'Old thing' })).toContainText(
      'You and the specification both changed this.',
    );
  },
);
