import { expect, test, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { appSettings } from '../../tests/world';
import { writeNow } from './later';
import { changeSettings, loadSettings, useSettings } from './settings';

test('changing settings then quitting at once still writes them, once', async () => {
  const engine = fakeEngine({ 'settings.get': () => appSettings() });
  await loadSettings();
  changeSettings({ zoom: 120 });
  changeSettings({ theme: 'dark' });
  await writeNow();
  expect(engine.paramsOf('settings.change')).toEqual([{ change: { zoom: 120, theme: 'dark' } }]);
});

test('engine news does not overwrite settings just changed and not yet written', async () => {
  const engine = fakeEngine({ 'settings.get': () => appSettings({ zoom: 100, theme: 'light' }) });
  await loadSettings();
  changeSettings({ zoom: 120 });
  fakeEngine({ 'settings.get': () => appSettings({ zoom: 100, theme: 'dark' }) });
  engine.emit({ type: 'settingsChanged' });
  await vi.waitFor(() => expect(useSettings.getState().theme).toBe('dark'));
  expect(useSettings.getState().zoom).toBe(120);
  await writeNow();
});

test('after a failed write the next change resends what was not written', async () => {
  fakeEngine({ 'settings.get': () => appSettings() });
  await loadSettings();
  fakeEngine({
    'settings.change': () => {
      throw new Error('đĩa đầy');
    },
  });
  changeSettings({ zoom: 120 });
  await writeNow();
  const engine = fakeEngine({});
  changeSettings({ theme: 'dark' });
  await writeNow();
  expect(engine.paramsOf('settings.change')).toEqual([{ change: { zoom: 120, theme: 'dark' } }]);
});

test('a stale read arriving late does not overwrite settings the user just changed', async () => {
  let answer = () => {};
  const engine = fakeEngine({ 'settings.get': () => appSettings() });
  await loadSettings();
  const late = fakeEngine({
    'settings.get': () =>
      new Promise((done) => {
        answer = () => done(appSettings());
      }),
  });
  late.emit({ type: 'settingsChanged' });
  changeSettings({ zoom: 120 });
  answer();
  await writeNow();
  expect(useSettings.getState().zoom).toBe(120);
  expect(late.paramsOf('settings.change')).toEqual([{ change: { zoom: 120 } }]);
  expect(engine.paramsOf('settings.change')).toEqual([]);
});

test('changing one entry during a read still takes entries another window just changed', async () => {
  let answer = () => {};
  fakeEngine({ 'settings.get': () => appSettings({ zoom: 100, theme: 'light' }) });
  await loadSettings();
  const late = fakeEngine({
    'settings.get': () =>
      new Promise((done) => {
        answer = () => done(appSettings({ zoom: 100, theme: 'dark' }));
      }),
  });
  late.emit({ type: 'settingsChanged' });
  changeSettings({ zoom: 120 });
  answer();
  await vi.waitFor(() => expect(useSettings.getState().theme).toBe('dark'));
  expect(useSettings.getState().zoom).toBe(120);
  await writeNow();
  // Only the entries the user changed are sent, so another window's entries cannot be overwritten.
  expect(late.paramsOf('settings.change')).toEqual([{ change: { zoom: 120 } }]);
});

test('two windows changing one entry at once end up the same, as the engine holds it', async () => {
  fakeEngine({ 'settings.get': () => appSettings({ zoom: 100 }) });
  await loadSettings();
  let kept = 100;
  let answer = () => {};
  const engine = fakeEngine({
    'settings.get': () => appSettings({ zoom: kept }),
    'settings.change': () =>
      new Promise((done) => {
        answer = () => done(null);
      }),
  });
  changeSettings({ zoom: 120 });
  const written = writeNow();
  await vi.waitFor(() => expect(engine.paramsOf('settings.change')).toHaveLength(1));
  // The other window writes later, but its news arrives before the answer to this window's write.
  kept = 150;
  engine.emit({ type: 'settingsChanged' });
  await vi.waitFor(() => expect(engine.paramsOf('settings.get')).toHaveLength(1));
  expect(useSettings.getState().zoom).toBe(120);
  answer();
  await written;
  await vi.waitFor(() => expect(useSettings.getState().zoom).toBe(150));
});

test('changing one field of a group sends only that field, leaving what another window changed', async () => {
  const start = appSettings();
  fakeEngine({ 'settings.get': () => start });
  await loadSettings();
  const engine = fakeEngine({ 'settings.get': () => start });
  const { history, send, shortcuts } = useSettings.getState();
  changeSettings({ history: { ...history, keep: 7 } });
  changeSettings({ send: { ...send, maxRedirects: null, verifyTls: false } });
  changeSettings({ shortcuts: { ...shortcuts, 'tab.close': 'Mod+1' } });
  await writeNow();
  expect(engine.paramsOf('settings.change')).toEqual([
    {
      change: {
        history: { keep: 7 },
        send: { maxRedirects: null, verifyTls: false },
        shortcuts: { 'tab.close': 'Mod+1' },
      },
    },
  ]);
});

test('a copy read while one field is unsent still takes the other fields of the group', async () => {
  const start = appSettings();
  fakeEngine({ 'settings.get': () => start });
  await loadSettings();
  const theirs = appSettings({ history: { ...start.history, enabled: false } });
  const engine = fakeEngine({ 'settings.get': () => theirs });
  changeSettings({ history: { ...useSettings.getState().history, keep: 7 } });
  engine.emit({ type: 'settingsChanged' });
  await vi.waitFor(() => expect(useSettings.getState().history.enabled).toBe(false));
  expect(useSettings.getState().history.keep).toBe(7);
  await writeNow();
});
