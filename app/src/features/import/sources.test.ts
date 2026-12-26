import { expect, test } from 'vitest';
import { foldersOf, isAddress, isPath, sourcesFrom } from './sources';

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

/** Một thư mục có đúng một file, như trình duyệt đưa cho trang. */
const folder = (name: string, content: string) => {
  const file = {
    name: 'a.yaml',
    isFile: true,
    file: (done: (file: File) => void) => done(new File([content], 'a.yaml')),
  };
  let left = [file];
  const readEntries = (done: (entries: unknown[]) => void) => {
    done(left);
    left = [];
  };
  return {
    kind: 'file',
    getAsFile: () => null,
    webkitGetAsEntry: () => ({
      name,
      isDirectory: true,
      createReader: () => ({ readEntries }),
    }),
  };
};

test('hai thư mục cùng tên không trộn vào nhau, kể cả khi thả ở hai lần', async () => {
  const both = { items: [folder('postman', 'một'), folder('postman', 'hai')] };
  const sources = await sourcesFrom(both as unknown as DataTransfer);
  expect(sources).toMatchObject([{ name: 'postman/a.yaml' }, { name: 'postman (2)/a.yaml' }]);
  const third = { items: [folder('postman', 'ba')] };
  const more = await sourcesFrom(third as unknown as DataTransfer, foldersOf(sources));
  expect(more).toMatchObject([{ name: 'postman (3)/a.yaml' }]);
});

test('nhận ra đường dẫn trên máy, không nhầm với nội dung file', () => {
  for (const text of ['/', '/Users/an/đơn hàng.json', '~/api', '"/a b.json"', 'file:///a.json']) {
    expect(isPath(text), text).toBe(true);
  }
  for (const text of ['', '// chú thích', '/* x */', '/a\n/b', 'https://a.vn', 'a/b.json']) {
    expect(isPath(text), text).toBe(false);
  }
});

test('nhận ra địa chỉ web và địa chỉ repo, không nhầm với nội dung file', () => {
  for (const text of ['https://a.vn/x.json ', 'git@github.com:a/b.git', 'ssh://git@a.vn/b']) {
    expect(isAddress(text), text).toBe(true);
  }
  for (const text of ['', 'curl https://a.vn', '{"a": "https://a.vn"}', 'a.vn']) {
    expect(isAddress(text), text).toBe(false);
  }
});
