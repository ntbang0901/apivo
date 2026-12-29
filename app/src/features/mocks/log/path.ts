/** Accented text is readable instead of `%C3%A1`. Bad encodings stay as received. */
export function shownPath(path: string): string {
  try {
    return decodeURI(path);
  } catch {
    return path;
  }
}
