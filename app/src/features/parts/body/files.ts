const isAbsolute = (path: string) => /^([/\\]|[a-z]:)/i.test(path);
const unify = (path: string) => path.replaceAll('\\', '/').replace(/\/+$/, '');

function relativeTo(path: string, root: string): string | null {
  const [file, folder] = [unify(path), unify(root)];
  return file.startsWith(`${folder}/`) ? file.slice(folder.length + 1) : null;
}

/** File nằm trong workspace thì ghi đường dẫn tương đối, để người khác mở workspace vẫn gửi được. */
export function toStored(path: string, root: string): string {
  return relativeTo(path, root) ?? path;
}

export function isOutside(path: string, root: string): boolean {
  if (!path || path.includes('{{')) return false;
  if (isAbsolute(path)) return relativeTo(path, root) === null;
  let depth = 0;
  for (const step of unify(path).split('/')) {
    if (step === '..') depth--;
    else if (step && step !== '.') depth++;
    if (depth < 0) return true;
  }
  return false;
}

export const fileName = (path: string) => unify(path).split('/').at(-1) ?? path;
