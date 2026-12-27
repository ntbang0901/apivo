/** Đường dẫn tính từ thư mục workspace, `null` khi file nằm ngoài. Luôn dùng `/` để Git mang đi được. */
export function inWorkspace(root: string, path: string): string | null {
  const slashed = (one: string) => one.replaceAll('\\', '/');
  const [folder, file] = [`${slashed(root)}/`, slashed(path)];
  return file.startsWith(folder) ? file.slice(folder.length) : null;
}
