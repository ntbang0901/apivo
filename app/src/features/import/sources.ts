import type { ImportSource } from '@/engine/api';
import { t } from '@/i18n';

const SKIPPED = ['.git', 'node_modules', 'target', 'dist'];
/** Nội dung đi qua bộ nhớ của trang, nên thả cả một ổ đĩa thì phải chỉ sang cách khác. */
const MOST = { files: 5000, bytes: 200 * 1024 * 1024 };

/** Tên các thư mục ngoài cùng đã được thả vào. */
export const foldersOf = (sources: ImportSource[]): string[] => [
  ...new Set(
    sources.flatMap((source) => {
      const [folder, ...rest] = source.type === 'file' ? source.name.split('/') : [];
      return folder && rest.length ? [folder] : [];
    }),
  ),
];

/**
 * File và thư mục được thả hay dán vào. Phải gọi ngay trong sự kiện, trước mọi lần chờ.
 *
 * `folders` là tên các thư mục đã có, vì repo nào cũng có thư mục `postman` và hai cái đó không được
 * trộn vào nhau.
 */
export async function sourcesFrom(
  data: DataTransfer,
  folders: string[] = [],
): Promise<ImportSource[]> {
  const dropped = [...data.items]
    .filter(({ kind }) => kind === 'file')
    .map((item) => ({ entry: item.webkitGetAsEntry?.(), file: item.getAsFile() }));
  const files: { name: string; file: File }[] = [];
  const names = new Set<string>();
  let bytes = 0;
  const add = (name: string, file: File) => {
    const free = freeName(name, names);
    names.add(free);
    files.push({ name: free, file });
    bytes += file.size;
    if (files.length > MOST.files || bytes > MOST.bytes) {
      throw new Error(t('Too much data to drop. Use Choose a folder or Choose files instead.'));
    }
  };
  const walk = async (entry: FileSystemEntry, path: string): Promise<void> => {
    if (isFile(entry)) add(path, await fileOf(entry));
    else if (isFolder(entry) && !SKIPPED.includes(entry.name)) {
      for (const child of await childrenOf(entry)) await walk(child, `${path}/${child.name}`);
    }
  };
  const taken = new Set(folders);
  for (const { entry, file } of dropped) {
    if (entry?.isDirectory) {
      const top = freeName(entry.name, taken);
      taken.add(top);
      await walk(entry, top);
    } else if (file) add(file.name, file);
  }
  return Promise.all(
    files.map(async ({ name, file }) => ({
      type: 'file' as const,
      name,
      content: await base64(file),
    })),
  );
}

/** Hai file ở hai thư mục khác nhau có thể cùng tên, mà trình duyệt chỉ cho biết tên. */
function freeName(name: string, taken: Set<string>): string {
  const dot = name.lastIndexOf('.');
  const [stem, extension] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ''];
  let free = name;
  for (let count = 2; taken.has(free); count += 1) {
    free = `${stem} (${count})${extension}`;
  }
  return free;
}

const isFile = (entry: FileSystemEntry): entry is FileSystemFileEntry => entry.isFile;
const isFolder = (entry: FileSystemEntry): entry is FileSystemDirectoryEntry => entry.isDirectory;

const fileOf = (entry: FileSystemFileEntry): Promise<File> =>
  new Promise((done, fail) =>
    entry.file(done, () => fail(new Error(t('Could not open {name}', { name: entry.name })))),
  );

async function childrenOf(folder: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> {
  const reader = folder.createReader();
  const all: FileSystemEntry[] = [];
  // Mỗi lần chỉ trả về một phần, tới khi trả về danh sách trống mới là hết.
  while (true) {
    const some = await new Promise<FileSystemEntry[]>((done, fail) =>
      reader.readEntries(done, fail),
    );
    if (!some.length) return all;
    all.push(...some);
  }
}

function base64(file: File): Promise<string> {
  return new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(String(reader.result).split(',')[1] ?? '');
    reader.onerror = () => fail(reader.error);
    reader.readAsDataURL(file);
  });
}

/** Đường dẫn tới một file hay thư mục trên máy này. */
export const isPath = (text: string): boolean =>
  /^["']?(file:\/\/|~\/|\/(?![/*])|[a-z]:[\\/])[^\n]*$/i.test(text.trim());

/** Địa chỉ web hay địa chỉ repo, tức là phải tải về mới biết bên trong có gì. */
export const isAddress = (text: string): boolean =>
  /^(https?:\/\/|ssh:\/\/|git@[^\s:]+:)\S+$/i.test(text.trim());
