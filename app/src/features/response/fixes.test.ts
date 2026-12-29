import { renderHook } from '@testing-library/react';
import { beforeEach, expect, it } from 'vitest';
import type { FailureKind } from '@/engine/api';
import { register } from '@/shell/registry';
import { blankCollection, blankRequest, blankSettings } from '@/state/blank';
import { docOf } from '@/state/docs';
import { useSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { fixesFor } from './fixes';

let engine: FakeEngine;

const start = (url = 'HTTPS://a.test/b?https:') => {
  engine = fakeEngine({ 'request.send': () => sendReport() });
  const doc = { kind: 'request' as const, ...blankRequest({ url }) };
  fillWorld([{ id: 'a', open: true, doc }]);
};
beforeEach(() => start());

const fixes = (kind: FailureKind, code = '') =>
  fixesFor(
    'a',
    sendReport({
      error: { kind, code, message: 'hỏng', hint: null, barred: null, keystore: null },
    }),
  );
const sent = () => engine.paramsOf('request.send').map(({ request }) => request.doc);

it('turning off certificate checks only changes this request, then sends again', async () => {
  fixes('certificate')[0]?.run();
  await expect.poll(sent).toMatchObject([{ settings: { verifyTls: false } }]);
  expect(useSettings.getState().send.verifyTls).toBe(true);
});

it('a server without TLS changes only the start of the URL', async () => {
  fixes('notTls')[0]?.run();
  await expect.poll(sent).toMatchObject([{ url: 'http://a.test/b?https:' }]);
});

it('a URL starting with a variable has nothing to fix on its behalf', () => {
  start('{{gốc}}/b');
  expect(fixes('notTls')).toEqual([]);
});

it.each([
  ['timeout', { timeoutMs: 0 }],
  ['redirects', { followRedirects: false }],
  ['protocol', { lenientParsing: true }],
] as const)('%s is fixed with one button', async (kind, settings) => {
  fixes(kind)[0]?.run();
  await expect.poll(sent).toMatchObject([{ settings }]);
});

it('allowing outside files must save the setting before sending', async () => {
  fixes('outsideFile')[0]?.run();
  await expect.poll(sent).toHaveLength(1);
  const methods = engine.calls.map(({ method }) => method);
  expect(methods.indexOf('settings.change')).toBeGreaterThanOrEqual(0);
  expect(methods.indexOf('settings.change')).toBeLessThan(methods.indexOf('request.send'));
});

it("a request in a collection with its own proxy opens that collection's settings", async () => {
  const settings = { ...blankSettings(), proxy: { mode: 'custom' as const, url: 'p.test:1' } };
  engine = fakeEngine({
    'item.lineage': () => [{ id: 'kho', name: 'Kho', settings }] as never,
  });
  fillWorld([
    { id: 'kho', open: true, doc: { kind: 'collection', ...blankCollection('Kho'), settings } },
    { id: 'a', parent: 'kho', open: true, doc: { kind: 'request', ...blankRequest() } },
  ]);
  register({
    id: 'thử',
    groupSections: [
      { id: 'settings', title: () => 'x', order: 1, component: () => null, holds: ['settings'] },
    ],
  });
  const shown = renderHook(() => useSection('group', 'kho', 'overview'));
  fixes('proxy')[0]?.run();
  await expect.poll(() => shown.result.current[0]).toBe('settings');
  expect(engine.paramsOf('item.lineage')).toEqual([{ id: 'kho' }]);
});

it('a refused connection is not blamed on the proxy', () => {
  expect(fixes('connect', 'ECONNREFUSED')).toEqual([]);
  expect(fixes('connect', 'ETIMEDOUT')).toHaveLength(1);
  expect(docOf('a')?.dirty).toBe(false);
});
