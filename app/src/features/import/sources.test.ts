import { expect, test } from 'vitest';
import { isAddress, sourcesFrom } from './sources';

/** Vài file lẻ được thả, như trình duyệt đưa cho trang. */
const dropped = (...files: File[]) =>
  ({
    items: files.map((file) => ({
      kind: 'file',
      getAsFile: () => file,
      webkitGetAsEntry: () => ({ isDirectory: false }),
    })),
  }) as unknown as DataTransfer;

test('hai file cùng tên từ hai thư mục đều được giữ', async () => {
  const sources = await sourcesFrom(
    dropped(new File(['mot'], 'đơn.json'), new File(['hai'], 'đơn.json'), new File([], '.env')),
  );
  expect(sources).toEqual([
    { type: 'file', name: 'đơn.json', content: btoa('mot') },
    { type: 'file', name: 'đơn (2).json', content: btoa('hai') },
    { type: 'file', name: '.env', content: '' },
  ]);
});

test('nhận ra địa chỉ web và địa chỉ repo, không nhầm với nội dung file', () => {
  for (const text of ['https://a.vn/x.json ', 'git@github.com:a/b.git', 'ssh://git@a.vn/b']) {
    expect(isAddress(text), text).toBe(true);
  }
  for (const text of ['', 'curl https://a.vn', '{"a": "https://a.vn"}', 'a.vn']) {
    expect(isAddress(text), text).toBe(false);
  }
});
