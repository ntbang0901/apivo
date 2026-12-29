import { expect, test } from 'vitest';
import { foldersOf, isAddress, isPath, sourcesFrom } from './sources';

/** A few loose files dropped, as the browser hands them to the page. */
const dropped = (...files: File[]) =>
  ({
    items: files.map((file) => ({
      kind: 'file',
      getAsFile: () => file,
      webkitGetAsEntry: () => ({ isDirectory: false }),
    })),
  }) as unknown as DataTransfer;

test('two files of the same name from two folders are both kept', async () => {
  const sources = await sourcesFrom(
    dropped(new File(['mot'], 'đơn.json'), new File(['hai'], 'đơn.json'), new File([], '.env')),
  );
  expect(sources).toEqual([
    { type: 'file', name: 'đơn.json', content: btoa('mot') },
    { type: 'file', name: 'đơn (2).json', content: btoa('hai') },
    { type: 'file', name: '.env', content: '' },
  ]);
});

/** A folder with exactly one file, as the browser hands it to the page. */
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

test('two folders of the same name are not mixed, even dropped separately', async () => {
  const both = { items: [folder('postman', 'một'), folder('postman', 'hai')] };
  const sources = await sourcesFrom(both as unknown as DataTransfer);
  expect(sources).toMatchObject([{ name: 'postman/a.yaml' }, { name: 'postman (2)/a.yaml' }]);
  const third = { items: [folder('postman', 'ba')] };
  const more = await sourcesFrom(third as unknown as DataTransfer, foldersOf(sources));
  expect(more).toMatchObject([{ name: 'postman (3)/a.yaml' }]);
});

test('recognizes paths on the machine without mistaking them for file content', () => {
  for (const text of ['/', '/Users/an/đơn hàng.json', '~/api', '"/a b.json"', 'file:///a.json']) {
    expect(isPath(text), text).toBe(true);
  }
  for (const text of ['', '// chú thích', '/* x */', '/a\n/b', 'https://a.vn', 'a/b.json']) {
    expect(isPath(text), text).toBe(false);
  }
});

test('recognizes web and repository addresses without mistaking them for file content', () => {
  for (const text of ['https://a.vn/x.json ', 'git@github.com:a/b.git', 'ssh://git@a.vn/b']) {
    expect(isAddress(text), text).toBe(true);
  }
  for (const text of ['', 'curl https://a.vn', '{"a": "https://a.vn"}', 'a.vn']) {
    expect(isAddress(text), text).toBe(false);
  }
});
