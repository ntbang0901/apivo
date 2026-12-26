/**
 * Những đường dẫn chỉ khác nhau đúng một chặng thì viết thành một dòng `~/a/{x, y}/b`, để danh sách nơi
 * sẽ đọc không dài quá mức mà vẫn đủ từng chỗ.
 */
export function together(paths: string[]): string[] {
  const split = paths.map((path) => path.split('/'));
  const [first] = split;
  if (!first || split.some((parts) => parts.length !== first.length)) return paths;
  const differs = first
    .map((part, at) => (split.some((parts) => parts[at] !== part) ? at : null))
    .filter((at) => at !== null);
  const [at, ...more] = differs;
  if (at === undefined || more.length) return paths;
  const either = `{${split.map((parts) => parts[at]).join(', ')}}`;
  return [first.map((part, index) => (index === at ? either : part)).join('/')];
}
