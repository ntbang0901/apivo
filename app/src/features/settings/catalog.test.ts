import { expect, it } from 'vitest';
import { appSettings } from '../../../tests/world';
import { differences, withValue } from './catalog';

it('kể ra đúng những mục khác nhau, có giá trị trước và sau khi nó nói lên điều gì', () => {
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
      title: 'Cách dùng theme',
      before: 'Theo máy sáng tối',
      after: 'Một theme tối',
    },
    { path: 'zoom', title: 'Cỡ giao diện', before: '100', after: '130' },
    { path: 'editor.vim', title: 'Dùng phím của Vim', before: 'Tắt', after: 'Bật' },
    { path: 'caFiles', title: 'CA được tin thêm', before: 'Để trống', after: '/tmp/ca.pem' },
    {
      path: 'send.verifyTls',
      title: 'Kiểm tra chứng chỉ của server',
      before: 'Bật',
      after: 'Tắt',
    },
  ]);
  expect(differences(before, appSettings())).toEqual([]);
});

it('cho thấy proxy và chứng chỉ mới là gì, vì chúng quyết định request đi đâu', () => {
  const before = appSettings();
  const after = appSettings({
    proxy: { ...before.proxy, mode: 'custom', host: 'la.test', bypass: ['a.test', 'b.test'] },
    certificates: [{ id: '1', host: 'https://b.test', cert: '/tmp/b.pem', key: '', enabled: true }],
  });
  const shown = differences(before, after).map(({ path, before, after }) => [path, before, after]);
  expect(shown).toEqual([
    ['proxy.mode', 'Theo hệ thống', 'Tự đặt'],
    ['proxy.host', 'Để trống', 'la.test'],
    ['proxy.bypass', 'Để trống', 'a.test, b.test'],
    ['certificates', 'Để trống', '/tmp/b.pem (https://b.test)'],
  ]);
});

it('mọi mục của cài đặt đều được kể khi khác', () => {
  const before = appSettings();
  const missed = Object.entries(before).flatMap(([group, value]) => {
    const isGroup = value !== null && typeof value === 'object' && !Array.isArray(value);
    const paths =
      isGroup && group !== 'shortcuts'
        ? Object.keys(value).map((key) => `${group}.${key}`)
        : [group];
    return paths.filter((path) => {
      const after = { ...before, ...withValue(before, path, 'khác') };
      return differences(before, after).length !== 1;
    });
  });
  // Header bị ẩn được chọn ở từng request, còn phần giới thiệu là việc app tự nhớ. Cả hai không có
  // dòng nào trong trang cài đặt.
  expect(missed).toEqual(['send.hiddenHeaders', 'intro.step', 'intro.done', 'intro.tourDue']);
});

it('theme trong file cài đặt mà bản này không có thì nói rõ, kể cả khi tên trùng hàm có sẵn', () => {
  for (const fixedTheme of ['cua-ban-sau', 'constructor', '__proto__']) {
    const [found] = differences(appSettings(), appSettings({ fixedTheme }));
    expect(found?.after).toBe(`${fixedTheme} (bản app này không có)`);
  }
});
