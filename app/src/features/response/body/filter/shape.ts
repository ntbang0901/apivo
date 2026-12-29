/**
 * Paths to the key names there, as the engine returns them: `/items/*` is every element of list `items`; `~`
 * and `/` in names are written `~0` and `~1`. In XML, attributes start with `@`.
 */
export type Shape = Record<string, string[] | undefined>;

export const below = (path: string, name: string) =>
  `${path}/${name.replaceAll('~', '~0').replaceAll('/', '~1')}`;

const MOST_ELEMENTS = 20_000;

/** The shape of an XML or HTML document. The first part is enough to suggest from. */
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

/** HTML element names are read back uppercase, while users type lowercase. */
const nameOf = (element: Element) =>
  element instanceof HTMLElement ? element.localName : element.tagName;
