import { splitTemplate } from './template';

const bytes = (text: string) => new TextEncoder().encode(text);

/** Đổi phần chữ thường, giữ nguyên các chỗ `{{biến}}` vì chưa biết giá trị của chúng. */
const aroundVariables = (text: string, change: (part: string) => string): string =>
  splitTemplate(text)
    .map((piece) => (piece.name === undefined ? change(piece.text) : piece.text))
    .join('');

/** Cả đoạn là đúng một biến, nên đổi bằng một hàm chạy lúc gửi. */
const alone = (text: string, call: string): string | null => {
  const [first, second] = splitTemplate(text);
  return first?.name !== undefined && !second ? `{{${first.name.trim()} | ${call}}}` : null;
};

export function encodeUrl(text: string): string {
  return (
    alone(text, 'url') ??
    aroundVariables(text, (part) =>
      // Nửa của một cặp ký tự thì `encodeURIComponent` ném lỗi.
      encodeURIComponent(part.toWellFormed?.() ?? part),
    )
  );
}

/** `null` khi chữ này không phải là URL đã mã hóa, hoặc giải mã ra vẫn y như cũ. */
export function decodeUrl(text: string): string | null {
  try {
    const decoded = decodeURIComponent(text);
    return decoded === text ? null : decoded;
  } catch {
    return null;
  }
}

/** `null` khi trong đoạn có biến lẫn với chữ: chưa biết giá trị thì không tính được Base64. */
export function encodeBase64(text: string): string | null {
  const whole = alone(text, 'base64');
  if (whole) return whole;
  if (splitTemplate(text).some(({ name }) => name !== undefined)) return null;
  return btoa(Array.from(bytes(text), (byte) => String.fromCharCode(byte)).join(''));
}

/** Nhận cả kiểu dùng trong URL và kiểu thiếu dấu `=`. `null` khi không ra được chữ. */
export function decodeBase64(text: string): string | null {
  const plain = text.replace(/\s+/g, '').replace(/-/g, '+').replace(/_/g, '/').replace(/=+$/, '');
  if (!plain || plain.length % 4 === 1 || /[^A-Za-z0-9+/]/.test(plain)) return null;
  try {
    const raw = Uint8Array.from(atob(plain), (letter) => letter.charCodeAt(0));
    return new TextDecoder('utf-8', { fatal: true }).decode(raw);
  } catch {
    return null;
  }
}

export interface Jwt {
  header: Record<string, unknown>;
  payload: Record<string, unknown>;
}

/** Đọc phần đầu và phần nội dung của một JWT. Không kiểm chữ ký. */
export function readJwt(text: string): Jwt | null {
  const parts = text
    .trim()
    .replace(/^Bearer\s+/i, '')
    .split('.');
  if (parts.length !== 3) return null;
  const [header, payload] = parts.map((part) => object(decodeBase64(part)));
  return header && payload ? { header, payload } : null;
}

function object(text: string | null | undefined): Record<string, unknown> | null {
  if (!text) return null;
  try {
    const value: unknown = JSON.parse(text, exactly);
    return value && typeof value === 'object' && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

/** Số dài quá mức JavaScript giữ được thì hiện đúng từng chữ số như trong token. */
function exactly(_: string, value: unknown, context?: { source?: string }): unknown {
  const isRounded = typeof value === 'number' && Math.abs(value) > Number.MAX_SAFE_INTEGER;
  return isRounded && context?.source ? context.source : value;
}
