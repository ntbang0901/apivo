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
  expect(engine.paramsOf('settings.set')).toMatchObject([
    { settings: { zoom: 120, theme: 'dark' } },
  ]);
});

test('tin từ phần ruột không đè lên cài đặt vừa đổi mà chưa kịp ghi', async () => {
  const engine = fakeEngine({ 'settings.get': () => appSettings() });
  await loadSettings();
  changeSettings({ zoom: 120 });
  engine.emit({ type: 'settingsChanged' });
  expect(engine.paramsOf('settings.get')).toHaveLength(1);
  expect(useSettings.getState().zoom).toBe(120);
  await writeNow();
  engine.emit({ type: 'settingsChanged' });
  expect(engine.paramsOf('settings.get')).toHaveLength(2);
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
  expect(late.paramsOf('settings.set')).toMatchObject([{ settings: { zoom: 120 } }]);
  expect(engine.paramsOf('settings.set')).toEqual([]);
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
  expect(late.paramsOf('settings.set')).toMatchObject([
    { settings: { zoom: 120, theme: 'dark' } },
  ]);
});
