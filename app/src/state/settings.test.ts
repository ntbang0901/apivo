import { expect, test, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { appSettings } from '../../tests/world';
import { writeNow } from './later';
import { changeSettings, loadSettings, useSettings } from './settings';

test('đổi cài đặt rồi tắt app ngay thì cài đặt vẫn được ghi, một lần', async () => {
  const engine = fakeEngine({ 'settings.get': () => appSettings() });
  await loadSettings();
  changeSettings({ zoom: 120 });
  changeSettings({ theme: 'dark' });
  await writeNow();
  expect(engine.paramsOf('settings.change')).toEqual([{ change: { zoom: 120, theme: 'dark' } }]);
});

test('tin từ phần ruột không đè lên cài đặt vừa đổi mà chưa kịp ghi', async () => {
  const engine = fakeEngine({ 'settings.get': () => appSettings({ zoom: 100, theme: 'light' }) });
  await loadSettings();
  changeSettings({ zoom: 120 });
  fakeEngine({ 'settings.get': () => appSettings({ zoom: 100, theme: 'dark' }) });
  engine.emit({ type: 'settingsChanged' });
  await vi.waitFor(() => expect(useSettings.getState().theme).toBe('dark'));
  expect(useSettings.getState().zoom).toBe(120);
  await writeNow();
});

test('ghi hỏng thì lần đổi sau gửi lại cả mục chưa ghi được', async () => {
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

test('bản cũ đang đọc dở về muộn thì không đè lên cài đặt người dùng vừa đổi', async () => {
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

test('đổi một mục trong lúc đang đọc thì những mục cửa sổ khác vừa đổi vẫn được nhận', async () => {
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
  // Chỉ mục người dùng đổi được gửi đi, nên mục của cửa sổ khác không thể bị đè.
  expect(late.paramsOf('settings.change')).toEqual([{ change: { zoom: 120 } }]);
});

test('hai cửa sổ đổi cùng một mục cùng lúc thì cuối cùng giống nhau, theo bản phần ruột giữ', async () => {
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
  // Cửa sổ kia ghi sau, nhưng tin của nó tới trước câu trả lời cho lượt ghi của cửa sổ này.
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
