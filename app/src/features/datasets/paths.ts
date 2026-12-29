/** Path from the workspace folder, `null` when the file is outside. Always `/`, so Git carries it. */
export function inWorkspace(root: string, path: string): string | null {
  const slashed = (one: string) => one.replaceAll('\\', '/');
  const [folder, file] = [`${slashed(root)}/`, slashed(path)];
  return file.startsWith(folder) ? file.slice(folder.length) : null;
}
