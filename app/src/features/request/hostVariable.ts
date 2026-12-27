import type { VisibleVariable } from '@/engine/api';

export interface HostVariable {
  name: string;
  value: string;
}

/**
 * Biến nên thay cho phần máy chủ viết cứng ở đầu địa chỉ: giá trị có `://`, khớp trọn tới dấu `/`,
 * `?` hoặc hết. Nhiều biến khớp thì lấy giá trị dài nhất, rồi biến được ưu tiên hơn. Biến bí mật
 * không được gợi ý, vì gợi ý là để lộ giá trị của nó.
 */
export function hostVariable(url: string, variables: VisibleVariable[]): HostVariable | null {
  let found: HostVariable | null = null;
  for (const { name, value, secret, fromVault, shadowed } of variables) {
    if (secret || fromVault || shadowed || typeof value !== 'string') continue;
    if (!value.includes('://') || !url.startsWith(value)) continue;
    const next = url.charAt(value.length);
    const isWhole = next === '' || next === '/' || next === '?' || value.endsWith('/');
    if (isWhole && value.length > (found?.value.length ?? 0)) found = { name, value };
  }
  return found;
}

export const swapped = (url: string, { name, value }: HostVariable): string =>
  `{{${name}}}${url.slice(value.length)}`;

/** Chỉ đổi lại phần máy chủ, giữ những gì gõ thêm sau đó. `null` khi phần đó đã bị sửa. */
export function swappedBack(url: string, { name, value }: HostVariable): string | null {
  const token = `{{${name}}}`;
  return url.startsWith(token) ? `${value}${url.slice(token.length)}` : null;
}
