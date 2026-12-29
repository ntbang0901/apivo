import { expect, it } from 'vitest';
import { appSettings } from '../../../tests/world';
import { differences, withValue } from './catalog';

it('lists exactly the differing entries, with old and new values when they mean something', () => {
  const before = appSettings();
  const after = appSettings({
    theme: 'dark',
    zoom: 130,
    editor: { ...before.editor, vim: true },
    send: { ...before.send, verifyTls: false },
    caFiles: ['/tmp/ca.pem'],
  });
  expect(differences(before, after)).toEqual([
    {
      path: 'theme',
      title: 'Theme mode',
      before: 'Match system',
      after: 'Single dark theme',
    },
    { path: 'zoom', title: 'Interface size', before: '100', after: '130' },
    { path: 'editor.vim', title: 'Use Vim keys', before: 'Off', after: 'On' },
    { path: 'caFiles', title: 'Extra trusted CAs', before: 'Leave empty', after: '/tmp/ca.pem' },
    {
      path: 'send.verifyTls',
      title: "Verify the server's certificate",
      before: 'On',
      after: 'Off',
    },
  ]);
  expect(differences(before, appSettings())).toEqual([]);
});

it('shows what the new proxy and certificates are, since they decide where requests go', () => {
  const before = appSettings();
  const after = appSettings({
    proxy: { ...before.proxy, mode: 'custom', host: 'la.test', bypass: ['a.test', 'b.test'] },
    certificates: [{ id: '1', host: 'https://b.test', cert: '/tmp/b.pem', key: '', enabled: true }],
  });
  const shown = differences(before, after).map(({ path, before, after }) => [path, before, after]);
  expect(shown).toEqual([
    ['proxy.mode', 'System', 'Custom'],
    ['proxy.host', 'Leave empty', 'la.test'],
    ['proxy.bypass', 'Leave empty', 'a.test, b.test'],
    ['certificates', 'Leave empty', '/tmp/b.pem (https://b.test)'],
  ]);
});

it('every settings entry is listed when it differs', () => {
  const before = appSettings();
  const missed = Object.entries(before).flatMap(([group, value]) => {
    const isGroup = value !== null && typeof value === 'object' && !Array.isArray(value);
    const paths =
      isGroup && group !== 'shortcuts'
        ? Object.keys(value).map((key) => `${group}.${key}`)
        : [group];
    return paths.filter((path) => {
      const after = { ...before, ...withValue(before, path, 'is not') };
      return differences(before, after).length !== 1;
    });
  });
  // Hidden headers are chosen per request, and the introduction is remembered by the app. Neither has a row
  // in settings.
  expect(missed).toEqual(['send.hiddenHeaders', 'intro.step', 'intro.done', 'intro.tourDue']);
});

it('a theme in the settings file that this version lacks is stated, even when the name matches a built-in function', () => {
  for (const fixedTheme of ['cua-ban-sau', 'constructor', '__proto__']) {
    const [found] = differences(appSettings(), appSettings({ fixedTheme }));
    expect(found?.after).toBe(`${fixedTheme} (not in this version)`);
  }
});
