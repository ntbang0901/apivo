/**
 * Paths differing in exactly one segment are written on one line `~/a/{x, y}/b`, so the list of places to
 * read stays short yet complete.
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
