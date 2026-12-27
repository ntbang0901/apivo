/** Chữ có dấu đọc được, thay vì `%C3%A1`. Mã hỏng thì để nguyên như lúc nhận. */
export function shownPath(path: string): string {
  try {
    return decodeURI(path);
  } catch {
    return path;
  }
}
