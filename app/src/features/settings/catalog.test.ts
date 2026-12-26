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
    { path: 'theme', title: 'Nền', before: '', after: '' },
    { path: 'zoom', title: 'Cỡ giao diện', before: '100', after: '130' },
    { path: 'editor.vim', title: 'Dùng phím của Vim', before: 'Tắt', after: 'Bật' },
    { path: 'caFiles', title: 'CA được tin thêm', before: '', after: '' },
    {
      path: 'send.verifyTls',
      title: 'Kiểm tra chứng chỉ của server',
      before: 'Bật',
      after: 'Tắt',
    },
  ]);
  expect(differences(before, appSettings())).toEqual([]);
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
  // Header bị ẩn được chọn ở từng request, không có dòng nào trong trang cài đặt.
  expect(missed).toEqual(['send.hiddenHeaders']);
});
