import { execFile } from 'node:child_process';
import { readFile, rename, stat, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { blankCollection } from '../../src/state/blank';
import { expect, test } from './app';
import { commandLine } from './bridge';

const run = promisify(execFile);
const exists = (path: string) =>
  stat(path).then(
    () => true,
    () => false,
  );

/** Puts the folder the way the earlier version of the app left it. */
async function madeEarlier(path: string) {
  const file = join(path, 's1post.yaml');
  await rename(join(path, 'apivo.yaml'), file);
  const text = await readFile(file, 'utf8');
  await writeFile(file, `# Shared by the team\n${text.replace('apivo: 1', 's1post: 1')}`);
  await writeFile(join(path, '.s1post-scan'), '{\n  "salt": "a1",\n  "ignored": []\n}\n');
}

test('a workspace from before the rename opens as it was and is renamed only on request', async ({
  bridge,
  workspace,
  openApp,
}) => {
  await workspace.add({ kind: 'collection', ...blankCollection('Orders 📦') });
  await madeEarlier(workspace.path);
  const before = await readFile(join(workspace.path, 's1post.yaml'), 'utf8');
  const page = await openApp();

  await expect(page.getByRole('treeitem', { name: 'Orders 📦' })).toBeVisible();
  await page.getByRole('button', { name: /^Switch workspace, / }).click();
  await page.getByRole('button', { name: 'Workspace settings' }).click();
  await expect(page.getByText('saved to s1post.yaml right away')).toBeVisible();
  expect(await readFile(join(workspace.path, 's1post.yaml'), 'utf8')).toBe(before);

  await page.getByRole('button', { name: 'Rename to apivo.yaml…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Rename the workspace file?' });
  await expect(dialog).toContainText("can't open this workspace");
  await dialog.getByRole('button', { name: 'Rename file' }).click();

  await expect(page.getByRole('button', { name: 'Rename to apivo.yaml…' })).toHaveCount(0);
  await expect(page.getByText('saved to apivo.yaml right away')).toBeVisible();
  expect(await readFile(join(workspace.path, 'apivo.yaml'), 'utf8')).toBe(
    before.replace('s1post: 1', 'apivo: 1'),
  );
  expect(await exists(join(workspace.path, 's1post.yaml'))).toBe(false);
  expect(await exists(join(workspace.path, '.apivo-scan'))).toBe(true);
  await expect(page.getByRole('treeitem', { name: 'Orders 📦' })).toBeVisible();

  // The command line reads the renamed folder, and its variable of the earlier name still counts.
  const { stdout } = await run(commandLine, ['collection', 'list'], {
    cwd: workspace.path,
    env: { ...process.env, APIVO_DATA: '', S1POST_DATA: join(bridge.folder, 'data') },
  });
  expect(stdout).toContain('Orders 📦');
});
