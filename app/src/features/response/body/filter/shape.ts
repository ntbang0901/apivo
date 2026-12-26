/**
 * Đường dẫn tới tên các khóa ở đó, như phần ruột trả về: `/items/*` là mọi phần tử của danh sách
 * `items`; `~` và `/` trong tên được viết thành `~0` và `~1`. Với XML, thuộc tính có `@` ở đầu.
 */
export type Shape = Record<string, string[] | undefined>;

export const below = (path: string, name: string) =>
  `${path}/${name.replaceAll('~', '~0').replaceAll('/', '~1')}`;

const MOST_ELEMENTS = 20_000;

/** Dáng của một tài liệu XML hoặc HTML. Phần đầu là đủ để gợi ý. */
export function shapeOf(document: Document): Shape {
  const found = new Map<string, Set<string>>();
  let left = MOST_ELEMENTS;
  const add = (path: string, name: string) => {
    const names = found.get(path) ?? new Set();
    found.set(path, names.add(name));
  };
  const walk = (element: Element, parent: string) => {
    if (left-- <= 0) return;
    const name = nameOf(element);
    add(parent, name);
    const path = below(parent, name);
    for (const attribute of element.attributes) add(path, `@${attribute.name}`);
    for (const child of element.children) walk(child, path);
  };
  if (document.documentElement) walk(document.documentElement, '');
  return Object.fromEntries([...found].map(([path, names]) => [path, [...names]]));
}

/** Tên thẻ trong tài liệu HTML được đọc ra bằng chữ hoa, còn người dùng gõ chữ thường. */
const nameOf = (element: Element) =>
  element instanceof HTMLElement ? element.localName : element.tagName;
