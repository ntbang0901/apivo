import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

// Pinning `Math.random` stands for every way of guessing it: what goes on the wire must not follow.
const BEFORE = `Math.random = () => 0.5;
pm.request.headers.upsert({ key: 'X-Nonce', value: CryptoJS.lib.WordArray.random(16).toString() });
pm.request.headers.upsert({ key: 'X-Sealed', value: CryptoJS.AES.encrypt('chữ Việt 🔐', 'pw1').toString() });`;

// The ciphertext was made by the crypto-js that earlier versions of the app shipped.
const AFTER = `pm.test('reads what an earlier version encrypted', () => {
  const sealed = 'U2FsdGVkX18tPwhVRHJU2Hf5qpYm/I+++7f4GqSC1ANiJM70reLGwpB7BifCw3OS';
  pm.expect(CryptoJS.AES.decrypt(sealed, 'pw1').toString(CryptoJS.enc.Utf8)).to.equal('old data, chữ Việt');
});
pm.test('reads what this request encrypted', () => {
  const sealed = pm.request.headers.get('X-Sealed');
  pm.expect(require('crypto-js').AES.decrypt(sealed, 'pw1').toString(CryptoJS.enc.Utf8)).to.equal('chữ Việt 🔐');
});`;

test('nonces and salts made by a script differ on every send, and old data still opens', async ({
  openApp,
  workspace,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Signing') });
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Signed order',
        url: `${server.url}/orders`,
        scripts: { beforeRequest: BEFORE, afterResponse: AFTER },
      }),
    },
    { parent },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Signing/ }).click();
  await page.getByRole('treeitem', { name: /Signed order/ }).dblclick();
  const send = page.getByRole('button', { name: 'Send', exact: true });

  for (const count of [1, 2]) {
    await send.click();
    await expect.poll(() => server.received.length).toBe(count);
    await expect(send).toBeVisible();
  }
  await page.getByRole('tab', { name: /Test results/ }).click();
  await expect(page.getByText('reads what an earlier version encrypted')).toBeVisible();
  await expect(page.getByText('reads what this request encrypted')).toBeVisible();
  await expect(page.getByRole('tab', { name: /Test results/ })).toContainText('2/2');

  const sent = (name: string) => server.received.map((request) => String(request.headers[name]));
  expect(sent('x-nonce')).toEqual([
    expect.stringMatching(/^[0-9a-f]{32}$/),
    expect.stringMatching(/^[0-9a-f]{32}$/),
  ]);
  expect(new Set(sent('x-nonce')).size).toBe(2);
  expect(new Set(sent('x-sealed')).size).toBe(2);
});
