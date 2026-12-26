/** Phần đường dẫn của một địa chỉ, ví dụ `/users/:id` trong `{{host}}/users/:id?page=1`. */
export function pathOf(url: string): string {
  const path = url
    .replace(/^[a-z][a-z0-9+.-]*:\/\//i, '')
    .replace(/^(\{\{[^{}]*\}\}|[^/?#{])*/, '')
    .replace(/[?#].*$/, '');
  return (path.startsWith('/') ? path : `/${path}`).toLowerCase();
}

/** Đoạn nhận giá trị nào cũng được: `:id`, `{{id}}`. */
const isOpen = (part: string): boolean => part.startsWith(':') || part.includes('{{');

/** Như `rate`, cho đường dẫn API. `/users/42` cũng tìm ra `/users/:id`. */
export function ratePath(typed: string, path: string): number {
  const wanted = typed.replace(/[?#].*$/, '').toLowerCase();
  // Cùng khớp thì đường dẫn ngắn hơn đứng trước.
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
