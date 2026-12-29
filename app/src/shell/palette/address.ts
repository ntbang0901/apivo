/** The path part of an address, for example `/users/:id` in `{{host}}/users/:id?page=1`. */
export function pathOf(url: string): string {
  const path = url
    .replace(/^[a-z][a-z0-9+.-]*:\/\//i, '')
    .replace(/^(\{\{[^{}]*\}\}|[^/?#{])*/, '')
    .replace(/[?#].*$/, '');
  return (path.startsWith('/') ? path : `/${path}`).toLowerCase();
}

/** A segment accepting any value: `:id`, `{{id}}`. */
const isOpen = (part: string): boolean => part.startsWith(':') || part.includes('{{');

/** Like `rate`, for API paths. `/users/42` also finds `/users/:id`. */
export function ratePath(typed: string, path: string): number {
  const wanted = typed.replace(/[?#].*$/, '').toLowerCase();
  // On equal matches the shorter path comes first.
  const short = 1 / (1 + path.length);
  if (path.startsWith(wanted)) return 8 + short;
  const parts = path.split('/');
  const asked = wanted.split('/');
  const isMatch = asked.every((part, index) => {
    const own = parts[index];
    if (own === undefined) return false;
    if (part && isOpen(own)) return true;
    return index === asked.length - 1 ? own.startsWith(part) : own === part;
  });
  if (isMatch) return 7 + short;
  return path.includes(wanted) ? 4 + short : 0;
}
