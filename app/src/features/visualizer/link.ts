/**
 * Địa chỉ mà trang hiển thị xin mở ở trình duyệt ngoài. Lời xin đến từ JavaScript lạ nên chỉ nhận địa
 * chỉ web và thư, và không nhận địa chỉ trỏ lại chính app.
 */
export function requestedLink(message: unknown): string | null {
  if (typeof message !== 'object' || message === null) return null;
  const { open } = message as { open?: unknown };
  if (typeof open !== 'string') return null;
  try {
    const url = new URL(open);
    if (!['http:', 'https:', 'mailto:'].includes(url.protocol)) return null;
    return url.origin === location.origin ? null : url.href;
  } catch {
    return null;
  }
}

/** Trang tự giới thiệu kênh của nó bằng lời nhắn này. */
export const isHandshake = (message: unknown): boolean =>
  (message as { s1post?: unknown } | null)?.s1post === 'visualizer';
