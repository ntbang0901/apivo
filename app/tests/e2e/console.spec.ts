import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('console cho thấy script in gì, hỏng ở đâu và request đi thế nào', async ({
  openApp,
  workspace,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Try') });
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Có script',
        url: `${server.url}/redirect`,
        scripts: {
          beforeRequest:
            "console.log('xin chào', { a: [1, 2] }, undefined);\nconsole.warn('coi chừng');",
          afterResponse: 'khongCo();',
        },
      }),
    },
    { parent },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Try/ }).click();
  await page.getByRole('treeitem', { name: /A script also picks requests/ }).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await expect(log.getByText(/xin chào/)).toBeVisible();
  await expect(log.getByText('coi chừng')).toBeVisible();
  await expect(log.getByText(/ReferenceError/)).toBeVisible();
  await expect(log.getByText('2 round trips')).toBeVisible();

  await page.getByRole('radio', { name: 'Errors' }).click();
  await expect(log.getByText('coi chừng')).toHaveCount(0);
  await page.getByRole('button', { name: 'Clear console' }).click();
  await expect(page.getByText('The console is empty')).toBeVisible();
});
