/**
 * Những gì chỉ của cửa sổ này. Hai cửa sổ mở cùng một workspace vẫn có tab, môi trường đang chọn và
 * cỡ khung riêng, kể cả sau khi tải lại trang.
 */

/** Phân biệt cửa sổ này với các cửa sổ khác khi nghe tin. */
export const WINDOW: string = crypto.randomUUID();

const PREFIX = 's1post ';

export function readOwn(key: string): string | null {
  return sessionStorage.getItem(PREFIX + key);
}

export function writeOwn(key: string, value: string | null): void {
  try {
    if (value === null) sessionStorage.removeItem(PREFIX + key);
    else sessionStorage.setItem(PREFIX + key, value);
  } catch {
    // Hết chỗ thì cửa sổ vẫn chạy đúng, chỉ là tải lại trang sẽ lấy trạng thái chung.
  }
}
